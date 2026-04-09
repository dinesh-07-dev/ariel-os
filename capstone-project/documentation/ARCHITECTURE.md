# System Architecture — AQI Monitor

Design overview, data flow, and component interactions.

---

## High-Level Architecture

```
┌─────────────────────────────────────────────────────────────────────┐
│                        ESP32 (Ariel OS)                             │
│                                                                      │
│  ┌───────────┐   ADC     ┌──────────────┐   f32    ┌────────────┐  │
│  │  MQ135    │──────────▶│  adc_task    │─────────▶│            │  │
│  │ gas sensor│           │  (async)     │          │   sensor   │  │
│  └───────────┘           └──────────────┘          │  channel   │  │
│                                                     │ (embassy)  │  │
│  ┌───────────┐  GPIO     ┌──────────────┐  (T, H)  │            │  │
│  │  DHT22    │──────────▶│  dht22_task  │─────────▶│            │  │
│  │temp+humid │           │  (async)     │          └─────┬──────┘  │
│  └───────────┘           └──────────────┘                │         │
│                                                           ▼         │
│                                          ┌────────────────────────┐ │
│                                          │     aqi_compute_task   │ │
│                                          │  ┌──────────────────┐  │ │
│                                          │  │  normalize_inputs │  │ │
│                                          │  │  predict_aqi()   │  │ │
│                                          │  │  aqi_category()  │  │ │
│                                          │  └──────────────────┘  │ │
│                                          └─────────┬──────────────┘ │
│                              ┌──────────┘                           │
│             ┌────────────────▼──────────────┐                       │
│             │         display_task           │                       │
│             │   I²C (PCF8574 → HD44780)     │                       │
│             └───────────────────────────────┘                       │
│                                                                      │
│  defmt/RTT serial log ──────────────────────────────── USB-UART ─▶  │
└─────────────────────────────────────────────────────────────────────┘
```

---

## Data Flow

```
MQ135 ADC (12-bit)
       │
       ▼
  adc_task                      DHT22 GPIO
  raw: u16 → f32                    │
       │                            ▼
       │                       dht22_task
       │                       temp: f32, hum: f32
       │                            │
       └──────────┬─────────────────┘
                  ▼
          SensorReading { mq135, temp, humidity }
          (sent via embassy channel, capacity=1)
                  │
                  ▼
          aqi_compute_task
          ┌──────────────────────────────────┐
          │  normalize_inputs([mq, t, h])    │
          │  → h1 = relu(W1·norm + B1)       │
          │  → h2 = relu(W2·h1 + B2)         │
          │  → aqi = WO·h2 + BO              │
          │  → clamped to [0, 500]           │
          └──────────────────────────────────┘
                  │
                  ▼
          AqiReading { aqi: f32, category: &str }
          (sent via embassy channel, capacity=1)
                  │
          ┌───────┴───────┐
          ▼               ▼
    display_task      serial log (defmt)
    (I²C LCD)         (RTT/UART)
```

---

## Task Scheduling (Ariel OS / Embassy)

| Task | Priority | Period | Stack |
|------|----------|--------|-------|
| `adc_task` | Normal | 2 s | 2 kB |
| `dht22_task` | Normal | 2 s | 2 kB |
| `aqi_compute_task` | Normal | on-demand (channel recv) | 4 kB |
| `display_task` | Normal | on-demand (channel recv) | 4 kB |

All tasks are spawned at boot via `#[ariel_os::task(autostart)]`.

---

## Module Structure

```
examples/aqi-monitor/
├── Cargo.toml                 ← dependencies & features
└── src/
    ├── main.rs                ← task spawning, ADC, DHT22, display logic
    └── aqi_model.rs           ← generated ANN weights + predict_aqi()
```

---

## Memory Budget (ESP32, release build)

| Region | Budget | Used |
|--------|--------|------|
| Flash (code) | 4 MB | ~150 KB |
| DRAM (data + BSS) | 320 KB | ~32 KB |
| IRAM (interrupt/critical) | 192 KB | ~8 KB |
| ANN weight constants | (in flash) | ~2.5 KB |

The ANN weights are stored in flash as `const` arrays — zero heap allocation.

---

## Communication Interfaces

| Interface | Peripheral | Pins | Speed |
|-----------|-----------|------|-------|
| ADC | ADC1_CH6 | GPIO 34 | 12-bit, 1 ksps |
| GPIO | DHT22 | GPIO 4 | 40 kbps (sensor protocol) |
| I²C | LCD PCF8574 | GPIO 21/22 | 100 kHz |
| UART | Serial log | TX=GPIO1 | 115200 baud |

---

## ANN Model Architecture

```
Input (3)          Layer 1 (12)       Layer 2 (6)       Output (1)
──────────         ────────────       ───────────        ─────────
mq135_adc  ──┐                                              AQI
temperature──┼──▶  12 × ReLU  ──▶   6 × ReLU  ──▶    (linear, f32)
humidity   ──┘
```

Parameters: 3×12 + 12 + 12×6 + 6 + 6×1 + 1 = **127 floats** = 508 bytes.

---

## Error Handling Strategy

| Error type | Handling |
|-----------|---------|
| DHT22 read failure | Log warning; skip current reading; retry in 2 s |
| ADC saturation | Clamp to 4095; log warning |
| I²C LCD timeout | Log error; continue without display |
| ANN output out of range | Clamp to [0, 500] in `predict_aqi()` |
| Channel full | Previous reading overwritten (capacity-1 channel) |
