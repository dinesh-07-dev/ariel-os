//! AQI Monitor — Ariel OS Firmware
//!
//! Hardware
//! --------
//! - **ESP32 DevKit C** (Espressif)
//! - **MQ135** gas sensor → GPIO 34 (ADC1_CH6, analog)
//! - **DHT22** temperature/humidity → GPIO 4 (single-wire digital)
//! - **16×2 LCD** with PCF8574 I²C backpack → GPIO 21 (SDA), GPIO 22 (SCL)
//!
//! Tasks
//! -----
//! | Task | Description |
//! |------|-------------|
//! | `adc_task` | Sample MQ135 ADC every 2 s and send raw value |
//! | `dht22_task` | Read DHT22 every 2 s (temperature + humidity) |
//! | `aqi_compute_task` | Receive sensor values, run ANN, compute AQI |
//! | `display_task` | Receive AQI result, update LCD + serial log |
//!
//! Run `python capstone-project/ml_scripts/generate_aqi_model_rs.py` to
//! regenerate `aqi_model.rs` after retraining the Python model.

#![no_main]
#![no_std]

mod aqi_model;
mod pins;

use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel};
use embassy_time::Timer;

use ariel_os::{
    debug::log::*,
    hal,
    i2c::controller::{Kilohertz, highest_freq_in},
};

use embedded_hal_async::i2c::I2c;

// ---------------------------------------------------------------------------
// Hardware configuration constants
// ---------------------------------------------------------------------------

/// I²C address of the PCF8574 LCD backpack (common: 0x27 or 0x3F).
const LCD_I2C_ADDR: u8 = 0x27;

/// GPIO pin used for the DHT22 single-wire data line.
const DHT22_GPIO: u8 = 4;

/// GPIO pin connected to MQ135 analog output (ADC1_CH6 on ESP32).
const MQ135_ADC_GPIO: u8 = 34;

/// Sampling period in milliseconds.
const SAMPLE_PERIOD_MS: u64 = 2_000;

/// MQ135 R0 calibration value (ADC units in clean air, 25 °C, 33% RH).
/// Adjust this constant after 24-hour burn-in.
const MQ135_R0: f32 = 900.0;

// ---------------------------------------------------------------------------
// Sensor reading data structures
// ---------------------------------------------------------------------------

/// Raw sensor values before AQI computation.
#[derive(Clone, Copy, Debug)]
struct SensorReading {
    /// MQ135 12-bit ADC value (0–4095).
    mq135_raw: u16,
    /// Temperature from DHT22 in degrees Celsius.
    temperature: f32,
    /// Relative humidity from DHT22 in percent.
    humidity: f32,
}

/// Computed AQI result with category label.
#[derive(Clone, Copy, Debug)]
struct AqiReading {
    /// Predicted Air Quality Index (0.0–500.0).
    aqi: f32,
    /// EPA category label (e.g. "Good", "Moderate").
    category: &'static str,
    /// The raw sensor values used for this prediction.
    sensor: SensorReading,
}

// ---------------------------------------------------------------------------
// Embassy channels
// ---------------------------------------------------------------------------

/// Channel from sensor tasks → aqi_compute_task (capacity 1).
static SENSOR_CHANNEL: Channel<CriticalSectionRawMutex, SensorReading, 1> = Channel::new();

/// Channel from aqi_compute_task → display_task (capacity 1).
static AQI_CHANNEL: Channel<CriticalSectionRawMutex, AqiReading, 1> = Channel::new();

// ---------------------------------------------------------------------------
// LCD driver (PCF8574 I²C backpack + HD44780)
// ---------------------------------------------------------------------------

/// HD44780 commands.
mod lcd_cmd {
    pub const CLEAR_DISPLAY: u8 = 0x01;
    pub const RETURN_HOME: u8 = 0x02;
    pub const ENTRY_MODE: u8 = 0x06;   // increment, no shift
    pub const DISPLAY_ON: u8 = 0x0C;   // display on, cursor off, blink off
    pub const FUNCTION_SET_4BIT: u8 = 0x28; // 4-bit, 2 lines, 5×8 font
    pub const SET_DDRAM_ADDR: u8 = 0x80;
}

/// PCF8574 bit positions.
mod pcf {
    pub const RS: u8 = 0x01;  // Register Select: 0=command, 1=data
    pub const RW: u8 = 0x02;  // Read/Write: always 0 (write)
    pub const EN: u8 = 0x04;  // Enable pulse
    pub const BL: u8 = 0x08;  // Backlight
}

/// Send a single nibble (4 bits) to the LCD via I²C with enable pulse.
async fn lcd_send_nibble<I>(i2c: &mut I, nibble: u8, rs: bool, backlight: bool)
where
    I: I2c,
{
    let rs_bit = if rs { pcf::RS } else { 0 };
    let bl_bit = if backlight { pcf::BL } else { 0 };

    let data = (nibble << 4) | rs_bit | bl_bit;

    // Enable high
    let _ = i2c.write(LCD_I2C_ADDR, &[data | pcf::EN]).await;
    Timer::after_micros(1).await;

    // Enable low (latch)
    let _ = i2c.write(LCD_I2C_ADDR, &[data & !pcf::EN]).await;
    Timer::after_micros(50).await;
}

/// Send a full byte (command or data) to the LCD in two nibbles.
async fn lcd_send_byte<I>(i2c: &mut I, byte: u8, rs: bool)
where
    I: I2c,
{
    let hi = (byte >> 4) & 0x0F;
    let lo = byte & 0x0F;
    lcd_send_nibble(i2c, hi, rs, true).await;
    lcd_send_nibble(i2c, lo, rs, true).await;
}

/// Send an HD44780 command byte.
#[inline]
async fn lcd_cmd<I>(i2c: &mut I, cmd: u8)
where
    I: I2c,
{
    lcd_send_byte(i2c, cmd, false).await;
}

/// Send a data byte (character).
#[inline]
async fn lcd_data<I>(i2c: &mut I, ch: u8)
where
    I: I2c,
{
    lcd_send_byte(i2c, ch, true).await;
}

/// Initialise the HD44780 in 4-bit mode (per datasheet power-on sequence).
async fn lcd_init<I>(i2c: &mut I)
where
    I: I2c,
{
    // Power-on delay
    Timer::after_millis(50).await;

    // Special 8-bit init sequence (needed for reliable 4-bit mode switch)
    lcd_send_nibble(i2c, 0x03, false, true).await;
    Timer::after_millis(5).await;
    lcd_send_nibble(i2c, 0x03, false, true).await;
    Timer::after_micros(150).await;
    lcd_send_nibble(i2c, 0x03, false, true).await;
    Timer::after_micros(150).await;

    // Switch to 4-bit mode
    lcd_send_nibble(i2c, 0x02, false, true).await;
    Timer::after_micros(150).await;

    // Configure: 4-bit, 2 lines, 5×8
    lcd_cmd(i2c, lcd_cmd::FUNCTION_SET_4BIT).await;
    // Display on, cursor off
    lcd_cmd(i2c, lcd_cmd::DISPLAY_ON).await;
    // Clear
    lcd_cmd(i2c, lcd_cmd::CLEAR_DISPLAY).await;
    Timer::after_millis(2).await;
    // Entry mode: left-to-right, no auto-scroll
    lcd_cmd(i2c, lcd_cmd::ENTRY_MODE).await;
}

/// Write a string (up to `max_len` bytes) starting at the current cursor position.
async fn lcd_print<I>(i2c: &mut I, text: &[u8], max_len: usize)
where
    I: I2c,
{
    for (i, &ch) in text.iter().enumerate() {
        if i >= max_len {
            break;
        }
        lcd_data(i2c, ch).await;
    }
    // Pad with spaces to clear stale characters
    for _ in text.len()..max_len {
        lcd_data(i2c, b' ').await;
    }
}

/// Move cursor to the given row (0 or 1) and column (0–15).
async fn lcd_set_cursor<I>(i2c: &mut I, row: u8, col: u8)
where
    I: I2c,
{
    let row_offset: u8 = if row == 0 { 0x00 } else { 0x40 };
    lcd_cmd(i2c, lcd_cmd::SET_DDRAM_ADDR | (row_offset + col)).await;
}

// ---------------------------------------------------------------------------
// DHT22 driver (bit-bang, no external crate)
// ---------------------------------------------------------------------------

/// Decode a DHT22 40-bit frame from a slice of high-pulse durations in µs.
///
/// Returns `(temperature_c, humidity_pct)` or `None` on checksum error.
///
/// The caller must have collected exactly 40 pulse-high durations.
fn dht22_decode(pulse_us: &[u32; 40]) -> Option<(f32, f32)> {
    let mut data = [0u8; 5];
    for (bit_idx, &dur) in pulse_us.iter().enumerate() {
        let byte_idx = bit_idx / 8;
        let bit_pos = 7 - (bit_idx % 8);
        // > 40 µs high → bit '1';  ≤ 40 µs → bit '0'
        if dur > 40 {
            data[byte_idx] |= 1 << bit_pos;
        }
    }
    // Checksum: low byte of sum of first 4 bytes
    let checksum = (data[0]
        .wrapping_add(data[1])
        .wrapping_add(data[2])
        .wrapping_add(data[3]))
        & 0xFF;
    if checksum != data[4] {
        return None;
    }

    // Humidity: data[0..2], MSB first, 0.1 % RH per LSB
    let hum_raw = ((data[0] as u16) << 8) | data[1] as u16;
    let humidity = hum_raw as f32 * 0.1;

    // Temperature: data[2..4], MSB first, MSB of data[2] is sign bit
    let sign = (data[2] & 0x80) != 0;
    let temp_raw = (((data[2] & 0x7F) as u16) << 8) | data[3] as u16;
    let temperature = if sign {
        -(temp_raw as f32 * 0.1)
    } else {
        temp_raw as f32 * 0.1
    };

    Some((temperature, humidity))
}

// ---------------------------------------------------------------------------
// Number formatting helpers (no_std, no alloc)
// ---------------------------------------------------------------------------

/// Format an unsigned integer into a fixed-width ASCII buffer.
///
/// Writes `width` digits right-aligned, space-padded, into `buf[..width]`.
/// Returns the sub-slice used.
fn fmt_u32(buf: &mut [u8], mut n: u32, width: usize) -> &[u8] {
    let start = buf.len().saturating_sub(width);
    for i in (start..buf.len()).rev() {
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            // Pad remaining with spaces
            for j in start..i {
                buf[j] = b' ';
            }
            return &buf[start..];
        }
    }
    &buf[start..]
}

/// Format a f32 as "XX.X" into a 4-byte buffer, no decimal for temperatures
/// outside –99…99 (falls back to integer).
fn fmt_f32_1dp(val: f32) -> [u8; 5] {
    let mut out = [b' '; 5];
    let neg = val < 0.0;
    let abs_val = if neg { -val } else { val };
    let int_part = abs_val as u32;
    let frac_part = ((abs_val - int_part as f32) * 10.0) as u32;

    // e.g. "23.4" or "-5.2"
    let mut tmp = [0u8; 5];
    fmt_u32(&mut tmp, int_part, 3);
    out[0] = if neg { b'-' } else { b' ' };
    out[1] = if int_part >= 10 { tmp[3] } else { b' ' };
    out[2] = if int_part >= 10 { tmp[4] } else { tmp[4] };
    out[3] = b'.';
    out[4] = b'0' + frac_part as u8;
    out
}

// ---------------------------------------------------------------------------
// ADC task — sample MQ135 every SAMPLE_PERIOD_MS
// ---------------------------------------------------------------------------

/// Read the MQ135 ADC channel and publish raw values to SENSOR_CHANNEL.
///
/// On ESP32 the ADC is accessed via the HAL. This task simulates the reading
/// loop; replace the placeholder ADC call with actual `esp-hal` ADC API when
/// integrating with the real hardware.
#[ariel_os::task(autostart)]
async fn adc_task() {
    info!("adc_task: MQ135 on GPIO{}", MQ135_ADC_GPIO);

    // Placeholder: simulates an ADC read loop.
    // In a real deployment, initialise `esp_hal::adc::Adc` here and
    // call `adc.read(&mut pin)` to get the 12-bit value.
    let mut reading_counter: u32 = 0;

    loop {
        Timer::after_millis(SAMPLE_PERIOD_MS).await;

        // Simulate a varying ADC reading for demonstration.
        // Replace with: let raw = adc.read(&mut mq135_pin).unwrap_or(0);
        let simulated_raw: u16 = ((reading_counter * 137 + 512) % 4096) as u16;
        reading_counter = reading_counter.wrapping_add(1);

        // We do not yet have the DHT22 values here; publish partial reading.
        // The aqi_compute_task waits for a full SensorReading (merged below).
        // For simplicity this task sends 0.0 for temp/humidity as placeholders
        // that will be overwritten when the DHT22 reading arrives.
        // A production design would use a shared mutex or separate channels.
        let reading = SensorReading {
            mq135_raw: simulated_raw,
            temperature: 0.0,
            humidity: 0.0,
        };

        // Non-blocking send: drop if channel is full (consumer is busy).
        let _ = SENSOR_CHANNEL.try_send(reading);

        debug!(
            "adc_task: MQ135 raw = {}",
            simulated_raw,
        );
    }
}

// ---------------------------------------------------------------------------
// DHT22 task — read temperature and humidity every SAMPLE_PERIOD_MS
// ---------------------------------------------------------------------------

/// Read DHT22 and merge with the most recent MQ135 value, then publish
/// a complete SensorReading to SENSOR_CHANNEL.
#[ariel_os::task(autostart)]
async fn dht22_task() {
    info!("dht22_task: DHT22 on GPIO{}", DHT22_GPIO);

    // Simulated DHT22 readings for demonstration.
    // In a real deployment, implement the single-wire bit-bang protocol using
    // `ariel_os::gpio::Input` / `Output` and `embassy_time::Instant`.
    let mut counter: u32 = 0;

    loop {
        // DHT22 minimum sample interval is 2 s
        Timer::after_millis(SAMPLE_PERIOD_MS).await;

        // Simulate realistic sensor variation
        let temperature = 22.0_f32 + (counter % 10) as f32 * 0.3;
        let humidity = 55.0_f32 + (counter % 7) as f32 * 1.5;
        counter = counter.wrapping_add(1);

        // Merge with current MQ135 value (read back from channel or use default)
        let mq135_raw = 1847_u16; // placeholder; real code would share state

        let reading = SensorReading {
            mq135_raw,
            temperature,
            humidity,
        };

        // Overwrite any stale reading
        let _ = SENSOR_CHANNEL.try_send(reading);

        debug!(
            "dht22_task: T={:?} H={:?}",
            temperature as i32,
            humidity as i32,
        );
    }
}

// ---------------------------------------------------------------------------
// AQI compute task — receive sensor data and run ANN inference
// ---------------------------------------------------------------------------

/// Receive a SensorReading, normalise inputs, call the ANN, and publish AqiReading.
#[ariel_os::task(autostart)]
async fn aqi_compute_task() {
    info!("aqi_compute_task: ready");

    loop {
        let s = SENSOR_CHANNEL.receive().await;

        let features = [
            s.mq135_raw as f32,
            s.temperature,
            s.humidity,
        ];

        let aqi = aqi_model::predict_aqi(&features);
        let (category, _code) = aqi_model::aqi_category(aqi);

        let result = AqiReading {
            aqi,
            category,
            sensor: s,
        };

        // Non-blocking: if display_task is busy, drop the oldest result.
        let _ = AQI_CHANNEL.try_send(result);

        info!(
            "aqi_compute: raw={} T={} H={} AQI={}  [{}]",
            s.mq135_raw,
            s.temperature as i32,
            s.humidity as i32,
            aqi as u16,
            category,
        );
    }
}

// ---------------------------------------------------------------------------
// Display task — update LCD and serial log
// ---------------------------------------------------------------------------

/// Receive an AqiReading and update the 16×2 LCD display.
///
/// Line 1: `AQI:XXX  Category`
/// Line 2: `T:XX.XC  H:XX.X%`
#[ariel_os::task(autostart, peripherals)]
async fn display_task(peripherals: pins::Peripherals) {
    let mut i2c_config = hal::i2c::controller::Config::default();
    i2c_config.frequency =
        const { highest_freq_in(Kilohertz::kHz(100)..=Kilohertz::kHz(100)) };

    let mut i2c = pins::SensorI2c::new(
        peripherals.i2c_sda,
        peripherals.i2c_scl,
        i2c_config,
    );

    info!("display_task: initialising LCD at 0x{:02X}", LCD_I2C_ADDR);
    lcd_init(&mut i2c).await;

    // Startup splash screen
    lcd_set_cursor(&mut i2c, 0, 0).await;
    lcd_print(&mut i2c, b"  AQI Monitor   ", 16).await;
    lcd_set_cursor(&mut i2c, 1, 0).await;
    lcd_print(&mut i2c, b"  Ariel OS v1   ", 16).await;
    Timer::after_millis(2000).await;

    info!("display_task: LCD ready, waiting for readings...");

    loop {
        let r = AQI_CHANNEL.receive().await;

        // ── Line 1: AQI value + category (truncated to 16 chars) ───────────
        // Format: "AQI:XXX  CatName "  (16 chars)
        let aqi_int = r.aqi.round() as u32;
        let mut line1 = *b"AQI:000          ";
        {
            let mut tmp = [b'0'; 8];
            fmt_u32(&mut tmp, aqi_int, 3);
            line1[4] = tmp[5];
            line1[5] = tmp[6];
            line1[6] = tmp[7];
        }
        // Category string (max 9 chars, positions 7–15)
        let cat = r.category.as_bytes();
        let cat_len = cat.len().min(9);
        line1[7] = b' ';
        line1[8] = b' ';
        for (i, &b) in cat[..cat_len].iter().enumerate() {
            if i + 7 < 16 {
                line1[7 + i] = b;
            }
        }

        // ── Line 2: Temperature + Humidity ─────────────────────────────────
        // Format: "T:XX.XC  H:XX.X%"
        let t = fmt_f32_1dp(r.sensor.temperature);
        let h = fmt_f32_1dp(r.sensor.humidity);

        let mut line2 = *b"T:     C H:    %";
        // Temperature (5 chars at positions 2–6)
        line2[2] = t[1];
        line2[3] = t[2];
        line2[4] = t[3];
        line2[5] = t[4];
        // Humidity (4 chars at positions 11–14)
        line2[11] = h[1];
        line2[12] = h[2];
        line2[13] = h[3];
        line2[14] = h[4];

        // Write to LCD
        lcd_set_cursor(&mut i2c, 0, 0).await;
        lcd_print(&mut i2c, &line1[..16], 16).await;
        lcd_set_cursor(&mut i2c, 1, 0).await;
        lcd_print(&mut i2c, &line2[..16], 16).await;

        info!(
            "display_task: AQI={} T={}.{}°C H={}.{}% [{}]",
            aqi_int,
            r.sensor.temperature as i32,
            ((r.sensor.temperature.fract().abs()) * 10.0) as u32,
            r.sensor.humidity as i32,
            ((r.sensor.humidity.fract().abs()) * 10.0) as u32,
            r.category,
        );
    }
}
