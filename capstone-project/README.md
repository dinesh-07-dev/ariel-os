# AQI Monitor — Ariel OS Capstone Project

A production-ready **Air Quality Index (AQI) Monitoring System** running on an ESP32
microcontroller with Ariel OS + Rust firmware and a scikit-learn ANN model trained in Python.

---

## Quick Start (5 steps)

### 1 · Install Python dependencies

```bash
# Works with Python 3.9 – 3.14+
pip install -r requirements.txt
```

### 2 · Train the ML model

```bash
cd ml_scripts
python train_aqi_model.py
```

### 3 · Generate Rust module

```bash
python generate_aqi_model_rs.py
# → ../examples/aqi-monitor/src/aqi_model.rs
```

### 4 · Build firmware

```bash
cd ..   # repo root
laze build -b espressif-esp32-devkitc -e aqi-monitor --release
```

### 5 · Flash & monitor

```bash
# Flash via esptool (no probe-rs required)
esptool.py -p /dev/ttyUSB0 -b 460800 \
  write_flash --flash_mode dio --flash_size detect 0x0 \
  build/bin/espressif-esp32-devkitc/cargo/xtensa-esp32-none-elf/release/aqi-monitor

# Serial output
cargo embed --chip esp32 --release 2>/dev/null | cat
```

---

## Hardware (~$22 USD)

| Component | Purpose | Cost |
|-----------|---------|------|
| ESP32 DevKit C | MCU | ~$5 |
| MQ135 gas sensor | CO₂/NH₃/benzene | ~$3 |
| DHT22 | Temperature + humidity | ~$4 |
| 16×2 I²C LCD (PCF8574) | Display | ~$5 |
| Breadboard + wires | Prototyping | ~$5 |

See [documentation/HARDWARE_BOM.md](documentation/HARDWARE_BOM.md) for full details.

---

## ML Model

- **Architecture**: 3 → 12 → 6 → 1 (ANN)
- **Inputs**: MQ135 raw ADC (0–4095), temperature (°C), humidity (%)
- **Output**: AQI value (0–500)
- **Framework**: scikit-learn `MLPRegressor`
- **No TensorFlow needed** — fully compatible with Python 3.14+

---

## Directory Layout

```
capstone-project/
├── README.md               ← you are here
├── requirements.txt        ← Python 3 deps (numpy, pandas, scikit-learn)
├── SETUP_GUIDE.md          ← Windows / Linux / Mac setup
├── TRAIN_INSTRUCTIONS.md   ← ML training tutorial
├── ml_scripts/             ← Python scripts
│   ├── train_aqi_model.py
│   ├── weights_to_rust.py
│   ├── generate_aqi_model_rs.py
│   └── test_model.py
├── documentation/          ← Full hardware + software docs
└── examples/               ← Sample outputs

examples/aqi-monitor/       ← Ariel OS firmware (repo root)
```

---

## Documentation Index

| Document | Description |
|----------|-------------|
| [SETUP_GUIDE.md](SETUP_GUIDE.md) | Full environment setup |
| [TRAIN_INSTRUCTIONS.md](TRAIN_INSTRUCTIONS.md) | ML training tutorial |
| [documentation/WIRING.md](documentation/WIRING.md) | ESP32 pin connections |
| [documentation/HARDWARE_BOM.md](documentation/HARDWARE_BOM.md) | Bill of materials |
| [documentation/SENSOR_SPECS.md](documentation/SENSOR_SPECS.md) | MQ135 / DHT22 / LCD specs |
| [documentation/ARCHITECTURE.md](documentation/ARCHITECTURE.md) | System design & data flow |
| [documentation/TESTING.md](documentation/TESTING.md) | Step-by-step testing |
| [documentation/TROUBLESHOOTING.md](documentation/TROUBLESHOOTING.md) | Common issues & fixes |
| [documentation/API_REFERENCE.md](documentation/API_REFERENCE.md) | Python & Rust API |

---

## License

Apache-2.0 / MIT — see repository root for details.
