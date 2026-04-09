# Sensor Specifications — AQI Monitor

Technical datasheets summary for MQ135, DHT22, and 16×2 LCD.

---

## 1 · MQ135 Gas Sensor

### Key Specifications

| Parameter | Value |
|-----------|-------|
| Operating voltage | 5 V DC (or 3.3 V with reduced sensitivity) |
| Heater voltage | 5 V |
| Heater current | ~180 mA |
| Output | Analog voltage (0–5 V) + digital threshold |
| Detection gases | NH₃, NOₓ, alcohol, benzene, smoke, CO₂ |
| Detection range | 10–300 ppm (CO₂ equivalent) |
| Pre-heat time | ≥24 hours for first use |
| Sensitivity | Rs/R0 varies 2–8 depending on gas |
| Load resistance | 10 kΩ (onboard) |

### ADC Mapping (ESP32, 3.3 V reference)

```
ADC raw = 0      →  0.00 V  →  cleanest air (after calibration)
ADC raw = 4095   →  3.30 V  →  maximum detectable pollution
```

> The ESP32 ADC is non-linear at the ends (< 100 mV and > 3000 mV).
> The ANN model was trained on the full 0–4095 range which accounts for this.

### Sensitivity Curve (CO₂)

```
Rs/R0
  8 │●
    │  ●
  4 │     ●
    │          ●
  2 │               ●
    │                     ●
  1 └──────────────────────────── ppm (log scale)
     10    30   100  300  1000
```

### Calibration

The MQ135 requires fresh-air calibration (R0 measurement):
1. Let the sensor warm up for 24 hours in clean air.
2. Read ADC; this corresponds to R0 (baseline).
3. Compare subsequent readings against R0 to compute Rs/R0 ratio.

The firmware stores R0 as a compile-time constant (`MQ135_R0` in `main.rs`).
Adjust after characterising your specific sensor.

---

## 2 · DHT22 (AM2302) Temperature & Humidity Sensor

### Key Specifications

| Parameter | Value |
|-----------|-------|
| Operating voltage | 3.3–5.5 V |
| Current draw | 1–1.5 mA during measurement; 40 µA standby |
| Temperature range | −40 °C to +80 °C |
| Temperature accuracy | ±0.5 °C |
| Humidity range | 0–100 % RH |
| Humidity accuracy | ±2–5 % RH |
| Sampling interval | ≥2 seconds |
| Protocol | Single-wire (proprietary, similar to 1-Wire) |
| Resolution | 0.1 °C / 0.1 % RH |
| Pull-up resistor | 10 kΩ to VCC |

### Single-Wire Timing Diagram

```
Host start signal:  LOW ≥ 800 µs  →  HIGH 20–40 µs
Sensor response  :  LOW 80 µs     →  HIGH 80 µs
Bit "0"          :  LOW 50 µs     →  HIGH 26–28 µs
Bit "1"          :  LOW 50 µs     →  HIGH 70 µs
```

The firmware uses a GPIO interrupt + timer to decode the 40-bit frame (16-bit
humidity, 16-bit temperature, 8-bit checksum).

### DHT22 Pinout

```
   ┌──────┐
   │      │  Pin 1: VCC (3.3 V)
   │DHT22 │  Pin 2: DATA (+ 10 kΩ pull-up)
   │      │  Pin 3: NC
   │      │  Pin 4: GND
   └──────┘
```

---

## 3 · 16×2 LCD with PCF8574 I²C Backpack

### LCD Specifications

| Parameter | Value |
|-----------|-------|
| Display | 16 characters × 2 lines |
| Character size | 5×8 dots |
| Controller | HD44780 (compatible) |
| Backlight | LED (blue or green) |
| Viewing angle | 6 o'clock |
| Operating voltage | 5 V |

### PCF8574 I²C Backpack

| Parameter | Value |
|-----------|-------|
| I²C address | 0x27 (A0=A1=A2=1) or 0x3F (A0=A1=A2=0) |
| I²C speed | Up to 400 kHz |
| VCC | 2.5–6 V |
| Logic level | 3.3 V / 5 V compatible |

### I²C Protocol (HD44780 via PCF8574)

Each byte sent via I²C maps to 8 GPIO pins of the PCF8574:

```
Bit 7 (P7) → D7
Bit 6 (P6) → D6
Bit 5 (P5) → D5
Bit 4 (P4) → D4
Bit 3 (P3) → Backlight (BL)
Bit 2 (P2) → Enable (E)
Bit 1 (P1) → Read/Write (RW)  — always 0 (write)
Bit 0 (P0) → Register Select (RS)
```

The firmware sends nibbles (4-bit mode): each character requires 4 I²C
transactions.

### LCD Display Layout (AQI Monitor)

```
Line 1: "AQI: 078  Good   "
Line 2: "T:24C  H:62%    "
```

---

## Sensor Comparison Table

| Property | MQ135 | DHT22 |
|----------|-------|-------|
| Parameter | Gas / VOC | Temp + Humidity |
| Interface | Analog ADC | Digital GPIO |
| Power | 3.3 V (5 V ideal) | 3.3–5 V |
| Warm-up | 24 h first use | 2 s per reading |
| Accuracy | ±10–20% (uncal) | ±0.5 °C / ±2% RH |
| Cost | ~$2.50 | ~$3.50 |
