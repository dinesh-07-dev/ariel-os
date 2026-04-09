# AQI Monitor — Ariel OS Example

Air Quality Index monitor firmware for the ESP32 DevKit C.

---

## Prerequisites

1. Python environment with `scikit-learn` installed (see `capstone-project/SETUP_GUIDE.md`).
2. Rust + ESP32 / Xtensa toolchain installed (`espup install`).
3. `laze` build system (`cargo install laze`).
4. `esptool.py` for flashing (`pip install esptool`).

---

## Step 1 — Generate ML Weights

Run the Python generator from the repo root to create `src/aqi_model.rs`:

```bash
cd capstone-project/ml_scripts
source ~/aqi_env/bin/activate
python generate_aqi_model_rs.py
```

> The placeholder `src/aqi_model.rs` already exists and will compile, but uses
> random weights. Always regenerate after training.

---

## Step 2 — Build

```bash
# From repo root
. ~/export-esp.sh    # Linux/Mac — activate Xtensa toolchain
laze build -b espressif-esp32-devkitc -e aqi-monitor --release
```

Expected output:
```
Compiling aqi-monitor ...
Finished release [optimized] target(s)
```

---

## Step 3 — Flash

```bash
esptool.py -p /dev/ttyUSB0 -b 460800 \
  write_flash --flash_mode dio --flash_size detect 0x0 \
  build/bin/espressif-esp32-devkitc/cargo/xtensa-esp32-none-elf/release/aqi-monitor
```

> Windows: replace `/dev/ttyUSB0` with `COM3` (or whichever COM port appears in Device Manager).

---

## Step 4 — Monitor

```bash
# Any 115200-baud serial terminal
screen /dev/ttyUSB0 115200

# or Python miniterm:
python -m serial.tools.miniterm /dev/ttyUSB0 115200
```

---

## Hardware Wiring

See `capstone-project/documentation/WIRING.md` for the full ASCII diagram.

| Signal | ESP32 GPIO |
|--------|-----------|
| MQ135 AOUT | GPIO 34 |
| DHT22 DATA | GPIO 4 |
| LCD SDA | GPIO 21 |
| LCD SCL | GPIO 22 |

---

## File Overview

| File | Description |
|------|-------------|
| `src/main.rs` | Tasks, LCD driver, DHT22 decoder, ADC loop |
| `src/aqi_model.rs` | ANN weights + `predict_aqi()` (auto-generated) |
| `Cargo.toml` | Rust dependencies |
| `laze.yml` | Board / context selection |

---

## Troubleshooting

See `capstone-project/documentation/TROUBLESHOOTING.md` for solutions to common
build, flash, and hardware issues.
