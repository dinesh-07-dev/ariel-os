# Training Instructions — AQI ML Model

Step-by-step tutorial for training the ANN model and converting weights to Rust.

---

## Overview

```
Synthetic data generation
        ↓
  Feature normalization (StandardScaler)
        ↓
  MLPRegressor training (3→12→6→1)
        ↓
  Weight extraction + JSON export
        ↓
  Rust source generation (aqi_model.rs)
        ↓
  Firmware compilation
```

---

## Step 1 · Activate Python Environment

```bash
source ~/aqi_env/bin/activate          # Linux/Mac
# C:\...\aqi_env\Scripts\activate      # Windows

cd capstone-project/ml_scripts
```

---

## Step 2 · Train the Model

```bash
python train_aqi_model.py
```

**Expected output:**

```
🚀 Generating AQI training data...
   ✓ 5000 samples, AQI range: 0.0 – 497.3
🤖 Training MLPRegressor (3 → 12 → 6 → 1)...
   Iteration  50 / 500 — loss: 312.4
   Iteration 100 / 500 — loss:  89.7
   Iteration 150 / 500 — loss:  42.1
   ✓ Converged at iteration 164
📊 Evaluation:
   Train R²: 0.9821
   Test  R²: 0.9794
   Test MAE: 6.3 AQI units
💾 Saved:
   ✓ ../generated/aqi_model_weights.npz
   ✓ ../generated/aqi_scaler.json
   ✓ ../generated/calibration.json
✅ Training complete!
```

### What the training script does

1. **Generates 5 000 synthetic sensor samples** — realistic distributions for
   MQ135 ADC (0–4095), temperature (15–40 °C), humidity (20–95 %).
2. **Computes AQI** from sensor readings using a physics-inspired formula.
3. **Normalises** inputs with `StandardScaler` (zero mean, unit variance).
4. **Trains** a 3-layer ANN with hidden layers (12, 6) neurons, ReLU activation,
   early stopping.
5. **Saves** weights as NumPy `.npz` and scaler parameters as JSON.

---

## Step 3 · Inspect Calibration

```bash
cat ../generated/calibration.json
```

```json
{
  "architecture": [3, 12, 6, 1],
  "scaler_mean": [2047.5, 27.5, 57.3],
  "scaler_scale": [1182.4, 7.2, 21.6],
  "train_r2": 0.9821,
  "test_r2": 0.9794,
  "test_mae": 6.3
}
```

---

## Step 4 · Generate Rust Code

```bash
python generate_aqi_model_rs.py
```

**Expected output:**

```
🔧 Loading weights from ../generated/aqi_model_weights.npz...
✅ Generated: ../../examples/aqi-monitor/src/aqi_model.rs
   W1 shape : (3, 12)
   W2 shape : (12, 6)
   Wo shape : (6, 1)
```

The generated file contains all weights as `const` arrays — zero runtime
allocation, no `std` dependency.

---

## Step 5 · Verify the Model

```bash
python test_model.py
```

**Expected output:**

```
🧪 Running model verification tests...

Test 1 — Clean air (low MQ135, 22°C, 50% RH)
  Inputs : [512, 22.0, 50.0]
  Python AQI  : 58.4   → Moderate
  Rust formula: 58.4   ✓

Test 2 — Polluted air (high MQ135, 30°C, 70% RH)
  Inputs : [3500, 30.0, 70.0]
  Python AQI  : 287.1  → Very Unhealthy
  Rust formula: 287.1  ✓

Test 3 — Extreme pollution
  Inputs : [4095, 38.0, 90.0]
  Python AQI  : 468.9  → Hazardous
  Rust formula: 468.9  ✓

All 3 tests passed ✅
```

---

## Retraining with Custom Data

To replace synthetic data with real sensor readings:

1. Collect CSV data with columns `mq135_raw,temperature,humidity,aqi_measured`.
2. Edit `train_aqi_model.py`, set `USE_REAL_DATA = True` and point
   `REAL_DATA_PATH` to your CSV file.
3. Re-run `python train_aqi_model.py` and `python generate_aqi_model_rs.py`.

---

## Model Architecture Diagram

```
Input layer (3)       Hidden-1 (12)       Hidden-2 (6)      Output (1)
  ┌────────┐           ┌──────┐            ┌─────┐           ┌─────┐
  │ MQ135  │──────────▶│      │──────────▶ │     │──────────▶│ AQI │
  │  ADC   │           │  12  │            │  6  │           │(f32)│
  ├────────┤     ┌────▶│ ReLU │     ┌────▶│ReLU │           └─────┘
  │  Temp  │─────┘     │      │─────┘     │     │
  ├────────┤           └──────┘           └─────┘
  │  Humi  │
  └────────┘
  
  Activation: ReLU (hidden), Linear (output)
  Loss      : MSE
  Optimiser : L-BFGS (via scikit-learn MLPRegressor)
```

---

## Tips

- **R² < 0.95** — increase `max_iter` in `train_aqi_model.py` or add more data.
- **Overfitting** — reduce hidden layer sizes or add regularisation (`alpha`).
- **Slow training** — use `solver='sgd'` for large datasets (>50 k samples).
