# Wiring Guide — AQI Monitor

Hardware connections for the ESP32 DevKit C.

---

## Pin Assignment Summary

| Signal | ESP32 GPIO | Notes |
|--------|-----------|-------|
| MQ135 AOUT | GPIO 34 (ADC1_CH6) | Analog only — no PWM |
| MQ135 VCC | 3.3 V | Some modules work better on 5 V |
| MQ135 GND | GND | |
| DHT22 DATA | GPIO 4 | 10 kΩ pull-up to 3.3 V required |
| DHT22 VCC | 3.3 V | |
| DHT22 GND | GND | |
| LCD SDA | GPIO 21 | I²C, 4.7 kΩ pull-up to 3.3 V |
| LCD SCL | GPIO 22 | I²C, 4.7 kΩ pull-up to 3.3 V |
| LCD VCC | 5 V | PCF8574 LCD backpack runs on 5 V |
| LCD GND | GND | |

> **Note:** ESP32 GPIO 34–39 are input-only (no internal pull-up). Always connect
> the DHT22 pull-up externally.

---

## Full Breadboard Diagram

```
                          ┌─────────────────────────────────────────────────┐
                          │              ESP32 DevKit C                     │
                          │                                                  │
  MQ135 Module            │  3V3 ●──────────────────────── VCC (MQ135)      │
  ┌──────────┐            │  GND ●──────────────────────── GND (MQ135)      │
  │ VCC ─────┼────────────┤  3V3                                             │
  │ GND ─────┼────────────┤  GND                                             │
  │ AOUT ────┼────────────┤  GPIO34 (ADC)   ← analog gas reading            │
  │ DOUT  (not used)      │                                                  │
  └──────────┘            │                                                  │
                          │                                                  │
  DHT22 Sensor            │  3V3 ●──┬──── VCC (DHT22)                       │
  ┌──────────┐            │         │                                        │
  │ VCC ─────┼────────────┤  3V3    │                                        │
  │ DATA ────┼────────────┤  GPIO4  │                                        │
  │          │            │         │ 10kΩ pull-up                           │
  │ NC   (pin 3 unused)   │         └──── DATA (DHT22)                       │
  │ GND ─────┼────────────┤  GND                                             │
  └──────────┘            │                                                  │
                          │                                                  │
  16×2 LCD (PCF8574)      │  5V  ●──────── VCC (LCD backpack)               │
  ┌──────────┐            │  GND ●──────── GND (LCD)                        │
  │ VCC ─────┼────────────┤  5V     4.7kΩ ──┬── GPIO21 (SDA) ──┤           │
  │ GND ─────┼────────────┤  GND            │                               │
  │ SDA ─────┼────────────┤  GPIO21     3V3─┘                               │
  │ SCL ─────┼────────────┤  GPIO22     4.7kΩ ──┬── GPIO22 (SCL) ──┤       │
  └──────────┘            │                     │                            │
                          │                 3V3─┘                            │
                          └─────────────────────────────────────────────────┘
```

---

## Schematic Notes

### MQ135 Gas Sensor
- Requires a 24–48 hour burn-in period before first use.
- The ADC input pin (GPIO34) is **input only** — no accidental output risk.
- If the module has a 5 V VCC pad and you observe low ADC readings, power it
  from the ESP32 **5V** (VUSB) rail instead of 3.3 V.

### DHT22 Temperature & Humidity
- Single-wire protocol — one GPIO with a pull-up resistor.
- Do **not** use GPIO 36 or 39 (input-only with no pull-up capability).
- Minimum sampling interval: 2 seconds (enforced in firmware).

### 16×2 LCD with PCF8574 I²C Backpack
- Default I²C address: `0x27` (some modules use `0x3F`).
- Run `laze build -b espressif-esp32-devkitc -e i2c-scanner` to discover address.
- Pull-up resistors (4.7 kΩ) on SDA/SCL to 3.3 V are **required** — the ESP32
  internal pull-ups are too weak for reliable I²C at 100 kHz.

---

## Quick-Connect Colour Coding

| Colour | Purpose |
|--------|---------|
| Red | 3.3 V power |
| Orange | 5 V power |
| Black | GND |
| Yellow | Analog signal (MQ135) |
| Green | DHT22 DATA |
| Blue | I²C SDA |
| Purple | I²C SCL |

---

## Powering the Circuit

**Via USB**: Plug the ESP32 DevKit C into a PC or USB power bank. The onboard
3.3 V regulator supplies the MCU; the **5V / VUSB** pin provides 5 V for the LCD.

**Via battery**: Use a regulated 5 V source (e.g. TP4056 + boost converter) with
a 3.3 V LDO for MQ135 and DHT22.

---

## I²C LCD Address Discovery

```bash
# Build the bundled i2c-scanner example
laze build -b espressif-esp32-devkitc -e i2c-scanner --release

# Flash and watch serial output
esptool.py -p /dev/ttyUSB0 -b 460800 write_flash 0x0 build/.../i2c-scanner
# → Found device at address 0x27
```

If address is `0x3F`, change `LCD_I2C_ADDR` in `examples/aqi-monitor/src/main.rs`.
