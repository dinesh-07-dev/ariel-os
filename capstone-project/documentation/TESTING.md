# Testing Guide — AQI Monitor

Step-by-step procedures to verify the hardware, firmware, and ML model.

---

## Overview

| Phase | What to test | Tools needed |
|-------|-------------|-------------|
| 1 · Python model | Data generation, training, weight conversion | Python + scikit-learn |
| 2 · Firmware build | Rust compilation | Cargo + laze |
| 3 · Hardware | Sensor connections | Multimeter (optional) |
| 4 · Flashed firmware | Serial output, LCD display | Serial monitor |
| 5 · Integration | AQI readings match expected ranges | Serial monitor + CSV |

---

## Phase 1 · Python Model Tests

### 1.1 Training

```bash
cd capstone-project/ml_scripts
source ~/aqi_env/bin/activate
python train_aqi_model.py
```

**Pass criteria:**
- No exceptions or `ImportError`.
- `Test R²` ≥ 0.95.
- Three files created in `../generated/`.

### 1.2 Rust code generation

```bash
python generate_aqi_model_rs.py
```

**Pass criteria:**
- File `../../examples/aqi-monitor/src/aqi_model.rs` exists.
- Contains `pub fn predict_aqi`.

### 1.3 Model verification

```bash
python test_model.py
```

**Pass criteria:**
- All 4 test cases show `✅ PASS`.
- `Determinism check: ✅ PASS`.

---

## Phase 2 · Firmware Build Tests

### 2.1 Check-only (no hardware needed)

```bash
cd /path/to/ariel-os
cargo check --manifest-path examples/aqi-monitor/Cargo.toml \
  --target xtensa-esp32-none-elf
```

**Pass criteria:** `Finished` with no errors.

### 2.2 Release build

```bash
laze build -b espressif-esp32-devkitc -e aqi-monitor --release
```

**Pass criteria:**
- Exit code 0.
- Binary exists at `build/bin/espressif-esp32-devkitc/cargo/xtensa-esp32-none-elf/release/aqi-monitor`.

---

## Phase 3 · Hardware Verification

### 3.1 Power rail check (multimeter)

With ESP32 connected via USB:

| Measurement point | Expected |
|-------------------|---------|
| 3V3 pin to GND | 3.30 ± 0.05 V |
| 5V pin to GND | 4.75–5.25 V |
| MQ135 VCC pin | 3.3 V (or 5 V if wired there) |
| DHT22 VCC pin | 3.3 V |
| LCD VCC pin | 5 V |

### 3.2 I²C address discovery

```bash
laze build -b espressif-esp32-devkitc -e i2c-scanner --release
esptool.py -p /dev/ttyUSB0 -b 460800 write_flash 0x0 \
  build/bin/.../i2c-scanner
```

Expected serial output:
```
Found device at address 0x27
Done checking.
```

---

## Phase 4 · Firmware Smoke Tests

### 4.1 Flash and monitor

```bash
esptool.py -p /dev/ttyUSB0 -b 460800 \
  write_flash --flash_mode dio --flash_size detect 0x0 \
  build/bin/espressif-esp32-devkitc/cargo/xtensa-esp32-none-elf/release/aqi-monitor

# Monitor (any serial terminal at 115200)
screen /dev/ttyUSB0 115200
# or: python -m serial.tools.miniterm /dev/ttyUSB0 115200
```

### 4.2 Expected serial output (first 30 seconds)

```
INFO AQI Monitor starting...
INFO LCD initialised at 0x27
INFO MQ135 ADC on GPIO34
INFO DHT22 on GPIO4
INFO --- Reading #1 ---
INFO   MQ135 raw : 1847
INFO   Temperature: 23.4 °C
INFO   Humidity  : 58.2 %
INFO   AQI       : 142.7  [Unhealthy for Sensitive Groups]
INFO --- Reading #2 ---
...
```

**Pass criteria:**
- No `ERROR` or `PANIC` lines.
- AQI values within 0–500.
- Temperature in plausible range (10–45 °C).
- Humidity in plausible range (10–100 %).

### 4.3 LCD display check

```
Line 1: "AQI:142  UnhSens"
Line 2: "T:23C  H:58%    "
```

---

## Phase 5 · Integration Tests

### 5.1 AQI category coverage test

Breathe on the MQ135 sensor (CO₂ from breath ≈ elevated pollution):
- AQI should increase from baseline.
- Category should change from "Good" to "Moderate" or higher.

### 5.2 Temperature accuracy check

Compare DHT22 reading against a reference thermometer — expect ±1–2 °C.

### 5.3 Long-run stability (1 hour)

Let the system run for 1 hour. Verify:
- No memory leaks (stable RAM usage — not easily measurable, but no panics).
- AQI readings remain in a reasonable range (not drifting to 0 or 500).
- LCD updates every ~2 seconds.

### 5.4 Save readings to CSV

Use a serial capture tool:

```bash
python -m serial.tools.miniterm /dev/ttyUSB0 115200 --raw > /tmp/aqi_log.txt
# Ctrl+] to stop
grep "AQI" /tmp/aqi_log.txt | awk '{print $3}' | head -20
```

---

## Automated Test Script

```bash
#!/bin/bash
set -e

echo "=== Phase 1: Python model ==="
cd capstone-project/ml_scripts
python train_aqi_model.py
python generate_aqi_model_rs.py
python test_model.py

echo "=== Phase 2: Firmware build ==="
cd ../../
laze build -b espressif-esp32-devkitc -e aqi-monitor --release

echo "=== All automated tests passed ==="
```

---

## Known Test Limitations

- ADC non-linearity at < 100 mV and > 3000 mV is not characterised.
- DHT22 humidity accuracy degrades > 80 % RH.
- MQ135 AQI mapping is approximate until calibrated with a reference instrument.
