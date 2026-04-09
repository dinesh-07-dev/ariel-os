// Board-specific pin assignments for the AQI Monitor.
// Only espressif-esp32-devkitc is supported; add more boards here as needed.

use ariel_os::hal::{i2c, peripherals};

// ──────────────────────────────────────────────────────────────────────────
// ESP32 DevKit C
// GPIO 21 = I2C SDA  (LCD PCF8574)
// GPIO 22 = I2C SCL  (LCD PCF8574)
// ──────────────────────────────────────────────────────────────────────────

#[cfg(context = "espressif-esp32-devkitc")]
pub type SensorI2c = i2c::controller::I2C0;

#[cfg(context = "espressif-esp32-devkitc")]
ariel_os::hal::define_peripherals!(Peripherals {
    i2c_sda: GPIO21,
    i2c_scl: GPIO22,
});
