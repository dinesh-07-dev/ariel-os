# Hardware Bill of Materials — AQI Monitor

Total estimated cost: **~$22 USD** (prices from AliExpress / Amazon, April 2025).

---

## Components

| # | Component | Specification | Qty | Unit Cost | Total | Source |
|---|-----------|--------------|-----|-----------|-------|--------|
| 1 | ESP32 DevKit C v4 | Espressif official | 1 | $5.00 | $5.00 | [AliExpress](https://aliexpress.com) |
| 2 | MQ135 Gas Sensor Module | Analog + digital output | 1 | $2.50 | $2.50 | [AliExpress](https://aliexpress.com) |
| 3 | DHT22 (AM2302) Sensor | −40 to 80 °C, 0–100% RH | 1 | $3.50 | $3.50 | [AliExpress](https://aliexpress.com) |
| 4 | 16×2 LCD with PCF8574 I²C backpack | 5 V, blue/green backlight | 1 | $4.00 | $4.00 | [AliExpress](https://aliexpress.com) |
| 5 | 830-tie breadboard | Full-size | 1 | $2.00 | $2.00 | [AliExpress](https://aliexpress.com) |
| 6 | Jumper wire kit | Male–Male, 20 cm | 1 set | $2.00 | $2.00 | [AliExpress](https://aliexpress.com) |
| 7 | 10 kΩ resistor | ¼ W, 5% tolerance | 1 | $0.05 | $0.05 | Bag of 100 |
| 8 | 4.7 kΩ resistors | ¼ W, 5% tolerance | 2 | $0.05 | $0.10 | Bag of 100 |
| 9 | Micro-USB cable | Data + power | 1 | $1.00 | $1.00 | Likely on hand |

**Grand total: ~$20.15** (add shipping ~$2).

---

## Optional Extras

| Component | Purpose | Cost |
|-----------|---------|------|
| 3D-printed enclosure | Protect the circuit | Free (if you have a printer) |
| LiPo battery + TP4056 | Portable operation | ~$4 |
| 5 V boost converter | Battery → 5 V rail | ~$2 |
| Extra MQ135 modules | Calibration comparison | ~$2.50 ea |

---

## Where to Buy (Alternatives)

| Retailer | Notes |
|----------|-------|
| **AliExpress** | Cheapest; 2–4 week shipping |
| **Amazon** | Prime shipping; 2–3× price |
| **Mouser / Digi-Key** | Best quality; good for professional builds |
| **local electronics shop** | Instant availability for prototyping |

---

## Tools Required

| Tool | Notes |
|------|-------|
| PC (Windows / Linux / macOS) | For programming |
| Micro-USB cable | Data capable (not charge-only) |
| Breadboard / jumper wires | Included in BOM above |
| Multimeter (optional) | Verify voltage rails |
| Oscilloscope (optional) | Debug I²C / DHT22 signal |

---

## Notes

- **ESP32 DevKit C v4** uses USB-C on newer revisions — verify the connector
  before ordering the cable.
- **MQ135** ships uncalibrated. Run the firmware for 24 hours before trusting
  absolute AQI readings; relative changes are meaningful from day 1.
- **PCF8574 LCD backpack** is usually pre-soldered to the LCD in Chinese kits;
  if you get them separately, solder it yourself.
