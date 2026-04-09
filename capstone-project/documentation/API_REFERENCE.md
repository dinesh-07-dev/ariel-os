# API Reference — AQI Monitor

Complete Python and Rust API documentation.

---

## Python API

### `train_aqi_model`

#### `generate_synthetic_data(n_samples, seed) → pd.DataFrame`

Generate synthetic MQ135/DHT22 sensor readings.

| Parameter | Type | Description |
|-----------|------|-------------|
| `n_samples` | `int` | Number of rows |
| `seed` | `int` | NumPy random seed |

**Returns:** DataFrame with columns `mq135_raw`, `temperature`, `humidity`, `aqi`.

---

#### `load_real_data(path) → pd.DataFrame`

Load a CSV file of real sensor readings.

| Parameter | Type | Description |
|-----------|------|-------------|
| `path` | `str` | Path to CSV (must have columns: mq135_raw, temperature, humidity, aqi) |

**Raises:** `ValueError` if required columns are missing.

---

#### `train_model(df, hidden_layers, max_iter, alpha, seed) → (MLPRegressor, StandardScaler, dict)`

Normalise features and train an MLPRegressor.

| Parameter | Type | Default | Description |
|-----------|------|---------|-------------|
| `df` | `pd.DataFrame` | — | Input data |
| `hidden_layers` | `tuple[int, ...]` | `(12, 6)` | Hidden layer sizes |
| `max_iter` | `int` | `500` | Max iterations |
| `alpha` | `float` | `1e-4` | L2 regularisation |
| `seed` | `int` | `42` | Random seed |

**Returns:** `(model, scaler, metrics_dict)`.
`metrics_dict` keys: `train_r2`, `test_r2`, `test_mae`.

---

#### `save_outputs(model, scaler, metrics, output_dir) → None`

Persist weights (`.npz`) and scaler (`.json`) to disk.

| Parameter | Type | Description |
|-----------|------|-------------|
| `model` | `MLPRegressor` | Trained model with 3 weight layers |
| `scaler` | `StandardScaler` | Fitted scaler (3 features) |
| `metrics` | `dict` | Evaluation metrics |
| `output_dir` | `pathlib.Path` | Output directory (created if absent) |

**Files written:**
- `aqi_model_weights.npz`
- `aqi_scaler.json`
- `calibration.json`

---

### `weights_to_rust`

#### `generate_rust_module(w1, b1, w2, b2, wo, bo, scaler_mean, scaler_scale) → str`

Render a complete `no_std`-compatible Rust source string.

| Parameter | Type | Shape | Description |
|-----------|------|-------|-------------|
| `w1` | `np.ndarray` | `(3, 12)` | Layer-1 weight matrix |
| `b1` | `np.ndarray` | `(12,)` | Layer-1 bias vector |
| `w2` | `np.ndarray` | `(12, 6)` | Layer-2 weight matrix |
| `b2` | `np.ndarray` | `(6,)` | Layer-2 bias vector |
| `wo` | `np.ndarray` | `(6, 1)` | Output weight vector |
| `bo` | `np.ndarray` | `(1,)` | Output bias |
| `scaler_mean` | `list[float]` | length 3 | StandardScaler mean |
| `scaler_scale` | `list[float]` | length 3 | StandardScaler scale |

**Returns:** Rust source string (write to `.rs` file).

---

### `test_model`

#### `python_forward_pass(features, scaler_mean, scaler_scale, w1, b1, w2, b2, wo, bo) → float`

Pure-Python ANN forward pass (mirrors generated Rust code).

| Parameter | Type | Description |
|-----------|------|-------------|
| `features` | `list[float]` | `[mq135_adc, temperature_c, humidity_pct]` |
| `scaler_mean` | `list[float]` | StandardScaler mean (length 3) |
| `scaler_scale` | `list[float]` | StandardScaler scale (length 3) |
| `w1` … `bo` | `np.ndarray` | Weight arrays |

**Returns:** Predicted AQI clamped to `[0, 500]`.

---

#### `aqi_category(aqi) → str`

Return the EPA AQI category name.

| AQI Range | Category |
|-----------|---------|
| 0–50 | Good |
| 51–100 | Moderate |
| 101–150 | Unhealthy for Sensitive Groups |
| 151–200 | Unhealthy |
| 201–300 | Very Unhealthy |
| 301–500 | Hazardous |

---

## Rust API (`aqi_model.rs`)

### Constants

| Constant | Type | Description |
|----------|------|-------------|
| `SCALER_MEAN` | `[f32; 3]` | StandardScaler mean for [mq135, temp, hum] |
| `SCALER_SCALE` | `[f32; 3]` | StandardScaler scale |
| `W1` | `[[f32; 12]; 3]` | Layer-1 weights |
| `B1` | `[f32; 12]` | Layer-1 biases |
| `W2` | `[[f32; 6]; 12]` | Layer-2 weights |
| `B2` | `[f32; 6]` | Layer-2 biases |
| `WO` | `[f32; 6]` | Output weights |
| `BO` | `f32` | Output bias |

---

### Functions

#### `pub fn predict_aqi(features: &[f32; 3]) -> f32`

Run the ANN forward pass.

**Arguments:**
- `features[0]` — MQ135 ADC reading as `f32` (0.0–4095.0)
- `features[1]` — Temperature in °C
- `features[2]` — Relative humidity in %

**Returns:** Predicted AQI clamped to `[0.0, 500.0]`.

**Example:**
```rust
use crate::aqi_model;

let features = [1847.0_f32, 23.4_f32, 58.2_f32];
let aqi = aqi_model::predict_aqi(&features);
```

---

#### `pub fn normalize_inputs(features: &[f32; 3]) -> [f32; 3]`

Apply StandardScaler normalisation.

**Arguments:** same as `predict_aqi`.
**Returns:** Normalised input array.

---

#### `pub fn aqi_category(aqi: f32) -> (&'static str, char)`

Map AQI to EPA category.

**Returns:** `(label, code)` where `code` is a single ASCII character.

| AQI Range | Label | Code |
|-----------|-------|------|
| 0–50 | `"Good"` | `'G'` |
| 51–100 | `"Moderate"` | `'M'` |
| 101–150 | `"Unhealthy-S"` | `'U'` |
| 151–200 | `"Unhealthy"` | `'H'` |
| 201–300 | `"Very Unhealthy"` | `'V'` |
| 301–500 | `"Hazardous"` | `'Z'` |

**Example:**
```rust
let (label, _code) = aqi_model::aqi_category(aqi);
info!("Category: {}", label);
```

---

## File Formats

### `aqi_model_weights.npz`

NumPy compressed archive. Keys: `w1`, `b1`, `w2`, `b2`, `wo`, `bo`.

### `aqi_scaler.json`

```json
{
  "mean": [2047.5, 27.5, 57.3],
  "scale": [1182.4, 7.2, 21.6]
}
```

### `calibration.json`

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

### `aqi_readings.csv`

```csv
timestamp,mq135_raw,temperature,humidity,aqi,category
2025-04-01T10:00:00,1847,23.4,58.2,142.7,Unhealthy-S
2025-04-01T10:00:02,1851,23.5,58.1,143.1,Unhealthy-S
```
