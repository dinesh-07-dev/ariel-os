# Setup Guide — AQI Monitor Capstone

Complete environment setup for Windows, Linux, and macOS.

---

## Prerequisites Checklist

- [ ] Python 3.9 or newer (3.14 fully supported)
- [ ] Rust + `rustup`
- [ ] `laze` build tool
- [ ] `esptool.py` for flashing
- [ ] USB-to-Serial driver (CP2102 / CH340)

---

## Part 1 · Python Environment

### Windows

```powershell
# 1. Install Python from https://python.org (tick "Add to PATH")
python --version          # must be 3.9+

# 2. Create virtual environment
python -m venv C:\Users\%USERNAME%\aqi_env
C:\Users\%USERNAME%\aqi_env\Scripts\activate

# 3. Install dependencies
pip install --upgrade pip
pip install -r requirements.txt
```

### Linux / macOS

```bash
# 1. Verify Python
python3 --version    # must be 3.9+

# 2. Create virtual environment
python3 -m venv ~/aqi_env
source ~/aqi_env/bin/activate

# 3. Install dependencies
pip install --upgrade pip
pip install -r requirements.txt
```

### Verify installation

```bash
python -c "import numpy, pandas, sklearn; print('OK')"
# Expected: OK
```

---

## Part 2 · Rust + Ariel OS Toolchain

### Install Rust

```bash
# All platforms (use Git Bash on Windows)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source $HOME/.cargo/env
```

### Xtensa (ESP32) target

```bash
rustup toolchain install nightly
rustup component add rust-src --toolchain nightly
cargo install espup
espup install            # installs xtensa toolchain + sets env vars
```

> **Windows**: run `%USERPROFILE%\.espressif\export.bat` in every new terminal.
> **Linux/macOS**: add `. ~/export-esp.sh` to your shell profile.

### Laze build system

```bash
cargo install laze
```

### esptool (flash utility)

```bash
pip install esptool       # installs into the active Python environment
```

---

## Part 3 · USB Drivers

### Windows
- **CP2102 chip** (common on ESP32 DevKit C): install from
  https://www.silabs.com/developers/usb-to-uart-bridge-vcp-drivers
- **CH340 chip** (some clones): install from
  https://www.wch-ic.com/downloads/CH341SER_ZIP.html

### Linux
No extra driver needed. Add yourself to the `dialout` group:
```bash
sudo usermod -aG dialout $USER
# Re-login or run: newgrp dialout
```

### macOS
Install the CP2102 driver from Silicon Labs if the device is not detected.

---

## Part 4 · Verify ESP32 Connection

```bash
# Linux/Mac
python -m esptool --port /dev/ttyUSB0 chip_id

# Windows (adjust COM port)
python -m esptool --port COM3 chip_id
```

Expected output contains: `Chip is ESP32-D0WDQ6`.

---

## Part 5 · Clone and Build

```bash
# 1. Repo should already be cloned; move to root
cd path/to/ariel-os

# 2. Activate Python env (for script runs)
source ~/aqi_env/bin/activate          # Linux/Mac
# C:\Users\%USERNAME%\aqi_env\Scripts\activate  # Windows

# 3. Train model
cd capstone-project/ml_scripts
python train_aqi_model.py

# 4. Generate Rust weights module
python generate_aqi_model_rs.py

# 5. Build firmware
cd ../../         # repo root
laze build -b espressif-esp32-devkitc -e aqi-monitor --release

# 6. Flash
esptool.py -p /dev/ttyUSB0 -b 460800 \
  write_flash --flash_mode dio --flash_size detect 0x0 \
  build/bin/espressif-esp32-devkitc/cargo/xtensa-esp32-none-elf/release/aqi-monitor
```

---

## Troubleshooting

| Symptom | Fix |
|---------|-----|
| `pip install` fails on numpy/pandas | Upgrade pip: `pip install --upgrade pip` |
| `No module named sklearn` | Activate virtual env first |
| `esptool: port not found` | Check USB cable; install driver (Part 3) |
| `laze: command not found` | Run `cargo install laze` again; check PATH |
| Rust compile error about xtensa | Run `. ~/export-esp.sh` (Linux) or `.espressif\export.bat` (Windows) |

For more help see [documentation/TROUBLESHOOTING.md](documentation/TROUBLESHOOTING.md).
