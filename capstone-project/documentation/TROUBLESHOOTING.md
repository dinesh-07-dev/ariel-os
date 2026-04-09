# Troubleshooting Guide — AQI Monitor

Solutions for the most common problems encountered during setup and operation.

---

## Python / ML Issues

### ❌ `No matching distribution found for numpy` / `scikit-learn`

**Cause:** You are running Python 3.14+ with old pinned version numbers.

**Fix:** The `requirements.txt` uses `>=` bounds compatible with Python 3.14.
Run:
```bash
pip install --upgrade pip
pip install -r requirements.txt
```

If still failing:
```bash
pip install numpy pandas scikit-learn   # install latest compatible versions
```

---

### ❌ `ModuleNotFoundError: No module named 'sklearn'`

**Cause:** Package installed in wrong environment (outside venv).

**Fix:**
```bash
# Always activate the virtual environment first
source ~/aqi_env/bin/activate          # Linux/Mac
# C:\...\aqi_env\Scripts\activate      # Windows

# Then install
pip install -r requirements.txt
```

---

### ❌ `pip install` hangs or SSL error

**Fix:**
```bash
pip install --trusted-host pypi.org --trusted-host files.pythonhosted.org \
  -r requirements.txt
```

---

### ❌ `train_aqi_model.py` exits with `ConvergenceWarning`

**Cause:** Model hasn't converged in `MAX_ITER` iterations.

**Fix:** Edit `train_aqi_model.py`, increase `MAX_ITER` from 500 to 1000:
```python
MAX_ITER: int = 1000
```
Re-run. Alternatively, check that Train R² > 0.95 — if so, the warning can be ignored.

---

### ❌ `test_model.py` fails with `FileNotFoundError`

**Cause:** `train_aqi_model.py` hasn't been run yet.

**Fix:** Run in order:
```bash
python train_aqi_model.py
python generate_aqi_model_rs.py
python test_model.py
```

---

## Rust / Firmware Issues

### ❌ `error: toolchain 'xtensa' is not installed`

**Fix:**
```bash
cargo install espup
espup install
. ~/export-esp.sh          # Linux/Mac
# %USERPROFILE%\.espressif\export.bat  # Windows
```

---

### ❌ `laze: command not found`

**Fix:**
```bash
cargo install laze
# If still not found, check PATH includes ~/.cargo/bin
export PATH="$HOME/.cargo/bin:$PATH"
```

---

### ❌ Build error: `can't find crate for 'std'`

**Cause:** `#![no_std]` firmware is being compiled with the wrong target.

**Fix:** Always build through `laze`, not raw `cargo build`:
```bash
laze build -b espressif-esp32-devkitc -e aqi-monitor --release
```

---

### ❌ `aqi_model.rs: no such file`

**Cause:** Rust code generation script hasn't been run.

**Fix:**
```bash
cd capstone-project/ml_scripts
python generate_aqi_model_rs.py
```

---

## Flashing Issues

### ❌ `esptool.py: serial port not found`

**Cause:** Wrong port name, missing driver, or charge-only USB cable.

**Fix (Linux):**
```bash
ls /dev/tty*     # look for /dev/ttyUSB0 or /dev/ttyACM0
sudo chmod a+rw /dev/ttyUSB0
```

**Fix (Windows):** Open Device Manager → check "Ports (COM & LPT)" for COMx.
Install [CP2102 driver](https://www.silabs.com/developers/usb-to-uart-bridge-vcp-drivers)
if "Unknown Device" appears.

**Fix (all):** Replace the USB cable with a data-capable one (not charge-only).

---

### ❌ `A fatal error occurred: Failed to connect to ESP32`

**Fix:**
1. Hold the **BOOT** button on the ESP32 while running `esptool.py`.
2. Release BOOT once the upload starts.

Or add a 100 µF capacitor between EN and GND.

---

### ❌ `Failed to open COM port (access denied)` — Windows

**Fix:** Close any open serial monitors (Arduino IDE, PuTTY, screen) that hold
the port open. Only one process can own a COM port at a time.

---

## Hardware / Sensor Issues

### ❌ MQ135 always reads 0 or 4095

**Possible causes:**
1. Power issue — sensor needs 5 V for proper heater current.
2. Wrong GPIO — must use a GPIO with ADC1 (GPIO 32–39).
3. Wire not connected — check continuity with multimeter.

**Fix:** Move MQ135 VCC to the **5V** pin on the ESP32, keep AOUT on GPIO 34.

---

### ❌ DHT22 always reads 0.0 °C / 0.0 % RH

**Possible causes:**
1. Missing 10 kΩ pull-up resistor on the DATA line.
2. Wrong GPIO — do not use GPIO 36/37/38/39 (no pull-up support).
3. Data wire and VCC/GND swapped.

**Fix:** Add 10 kΩ between DATA and 3.3 V. Verify pin order on the DHT22:
Pin 1 = VCC, Pin 2 = DATA, Pin 3 = NC, Pin 4 = GND.

---

### ❌ LCD shows nothing / garbage characters

**Possible causes:**
1. Wrong I²C address (0x27 vs 0x3F).
2. Missing I²C pull-up resistors.
3. LCD powered at 3.3 V instead of 5 V.

**Fix:**
1. Run `i2c-scanner` to find the correct address (see WIRING.md).
2. Update `LCD_I2C_ADDR` in `main.rs`.
3. Add 4.7 kΩ pull-ups on SDA and SCL to 3.3 V.
4. Connect LCD VCC to the **5V** pin.

---

## Serial Output Issues

### ❌ Garbled serial output

**Fix:** Ensure baud rate is set to **115200** in your terminal.

### ❌ No serial output after flashing

**Fix:** Press the **EN/RST** button on the ESP32 to reset it after flashing.

### ❌ `defmt: version mismatch`

**Fix:**
```bash
cargo update
laze build -b espressif-esp32-devkitc -e aqi-monitor --release
```

---

## Getting More Help

- **Ariel OS docs**: https://ariel-os.github.io/ariel-os/
- **ESP32 datasheet**: https://www.espressif.com/sites/default/files/documentation/esp32_datasheet_en.pdf
- **MQ135 datasheet**: https://www.olimex.com/Products/Components/Sensors/SNS-MQ135/resources/SNS-MQ135.pdf
- **DHT22 datasheet**: https://www.sparkfun.com/datasheets/Sensors/Temperature/DHT22.pdf
- **Embassy framework**: https://embassy.dev/
