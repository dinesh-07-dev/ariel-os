"""
train_aqi_model.py
==================
Generate synthetic sensor data and train a 3-layer ANN (MLPRegressor) to
predict the Air Quality Index (AQI) from MQ135/DHT22 readings.

Usage
-----
    python train_aqi_model.py

Outputs (saved in ../generated/)
---------------------------------
    aqi_model_weights.npz   – NumPy weight arrays
    aqi_scaler.json         – StandardScaler parameters
    calibration.json        – Architecture + evaluation metrics

Compatible with Python 3.9 – 3.14+ (no TensorFlow required).
"""

from __future__ import annotations

import json
import logging
import os
import sys
from pathlib import Path
from typing import Tuple

import numpy as np
import pandas as pd
from sklearn.model_selection import train_test_split
from sklearn.neural_network import MLPRegressor
from sklearn.preprocessing import StandardScaler

# ---------------------------------------------------------------------------
# Configuration
# ---------------------------------------------------------------------------

RANDOM_SEED: int = 42
N_SAMPLES: int = 5000

# Set True and adjust path to train on real sensor CSV data.
USE_REAL_DATA: bool = False
REAL_DATA_PATH: str = "../examples/aqi_readings.csv"

HIDDEN_LAYERS: Tuple[int, ...] = (12, 6)
MAX_ITER: int = 500
ALPHA: float = 1e-4          # L2 regularisation

GENERATED_DIR: Path = Path(__file__).parent.parent / "generated"

# ---------------------------------------------------------------------------
# Logging
# ---------------------------------------------------------------------------

logging.basicConfig(
    level=logging.INFO,
    format="%(message)s",
    stream=sys.stdout,
)
log = logging.getLogger(__name__)


# ---------------------------------------------------------------------------
# Data generation
# ---------------------------------------------------------------------------

def generate_synthetic_data(n_samples: int, seed: int) -> pd.DataFrame:
    """Generate synthetic MQ135/DHT22 sensor readings with AQI labels.

    The AQI formula combines:
    - A gas concentration component derived from MQ135 ADC output.
    - A temperature deviation penalty (comfort band: 20–28 °C).
    - A humidity deviation penalty (comfort band: 40–70 % RH).

    Parameters
    ----------
    n_samples:
        Number of rows to generate.
    seed:
        NumPy random seed for reproducibility.

    Returns
    -------
    pd.DataFrame with columns: mq135_raw, temperature, humidity, aqi.
    """
    rng = np.random.default_rng(seed)

    mq135_raw = rng.integers(0, 4096, n_samples).astype(np.float32)
    temperature = rng.uniform(15.0, 40.0, n_samples).astype(np.float32)
    humidity = rng.uniform(20.0, 95.0, n_samples).astype(np.float32)

    # Gas component: 0–250 AQI units
    gas_component = (mq135_raw / 4095.0) * 250.0

    # Temperature penalty: 0–40 units (worst at extremes)
    temp_penalty = np.clip(
        np.abs(temperature - 24.0) * 3.0,
        0.0, 40.0,
    )

    # Humidity penalty: 0–30 units
    humi_penalty = np.clip(
        np.abs(humidity - 55.0) * 0.8,
        0.0, 30.0,
    )

    # Baseline offset: 30 AQI (even in clean air)
    aqi = 30.0 + gas_component + temp_penalty + humi_penalty

    # Add realistic measurement noise
    noise = rng.normal(0.0, 5.0, n_samples)
    aqi = np.clip(aqi + noise, 0.0, 500.0).astype(np.float32)

    return pd.DataFrame(
        {
            "mq135_raw": mq135_raw,
            "temperature": temperature,
            "humidity": humidity,
            "aqi": aqi,
        }
    )


def load_real_data(path: str) -> pd.DataFrame:
    """Load real sensor data from a CSV file.

    The CSV must contain columns: mq135_raw, temperature, humidity, aqi.

    Parameters
    ----------
    path:
        Path to the CSV file (relative to this script or absolute).

    Returns
    -------
    Validated pd.DataFrame.
    """
    df = pd.read_csv(path)
    required = {"mq135_raw", "temperature", "humidity", "aqi"}
    missing = required - set(df.columns)
    if missing:
        raise ValueError(f"CSV is missing columns: {missing}")
    log.info("   ✓ Loaded %d rows from %s", len(df), path)
    return df[list(required)].dropna().reset_index(drop=True)


# ---------------------------------------------------------------------------
# Training
# ---------------------------------------------------------------------------

def train_model(
    df: pd.DataFrame,
    hidden_layers: Tuple[int, ...],
    max_iter: int,
    alpha: float,
    seed: int,
) -> Tuple[MLPRegressor, StandardScaler, dict]:
    """Normalise features and train an MLPRegressor.

    Parameters
    ----------
    df:
        DataFrame with mq135_raw, temperature, humidity, aqi columns.
    hidden_layers:
        Tuple of hidden layer sizes, e.g. (12, 6).
    max_iter:
        Maximum training iterations.
    alpha:
        L2 regularisation parameter.
    seed:
        Random seed.

    Returns
    -------
    model:
        Trained MLPRegressor.
    scaler:
        Fitted StandardScaler.
    metrics:
        Dict with train_r2, test_r2, test_mae.
    """
    feature_cols = ["mq135_raw", "temperature", "humidity"]
    X = df[feature_cols].to_numpy(dtype=np.float32)
    y = df["aqi"].to_numpy(dtype=np.float32)

    scaler = StandardScaler()
    X_scaled = scaler.fit_transform(X)

    X_train, X_test, y_train, y_test = train_test_split(
        X_scaled, y, test_size=0.2, random_state=seed
    )

    log.info("🤖 Training MLPRegressor %s → %s → 1 ...", list(hidden_layers[0:1]), list(hidden_layers[1:]))

    model = MLPRegressor(
        hidden_layer_sizes=hidden_layers,
        activation="relu",
        solver="lbfgs",
        alpha=alpha,
        max_iter=max_iter,
        random_state=seed,
        verbose=False,
    )
    model.fit(X_train, y_train)

    train_r2 = float(model.score(X_train, y_train))
    test_r2 = float(model.score(X_test, y_test))
    test_mae = float(np.mean(np.abs(model.predict(X_test) - y_test)))

    metrics = {
        "train_r2": round(train_r2, 4),
        "test_r2": round(test_r2, 4),
        "test_mae": round(test_mae, 2),
    }

    log.info("📊 Evaluation:")
    log.info("   Train R²: %.4f", train_r2)
    log.info("   Test  R²: %.4f", test_r2)
    log.info("   Test MAE: %.1f AQI units", test_mae)

    return model, scaler, metrics


# ---------------------------------------------------------------------------
# Saving
# ---------------------------------------------------------------------------

def save_outputs(
    model: MLPRegressor,
    scaler: StandardScaler,
    metrics: dict,
    output_dir: Path,
) -> None:
    """Persist model weights, scaler parameters and calibration JSON.

    Parameters
    ----------
    model:
        Trained MLPRegressor (must have 3 coefficient layers: W1, W2, Wo).
    scaler:
        Fitted StandardScaler with 3 features.
    metrics:
        Evaluation metrics dict.
    output_dir:
        Directory to write files into (created if absent).
    """
    output_dir.mkdir(parents=True, exist_ok=True)

    # Unpack weight layers
    w1, b1 = model.coefs_[0], model.intercepts_[0]   # (3, 12), (12,)
    w2, b2 = model.coefs_[1], model.intercepts_[1]   # (12, 6), (6,)
    wo, bo = model.coefs_[2], model.intercepts_[2]   # (6, 1), (1,)

    np.savez(
        output_dir / "aqi_model_weights.npz",
        w1=w1, b1=b1,
        w2=w2, b2=b2,
        wo=wo, bo=bo,
    )
    log.info("   ✓ %s", output_dir / "aqi_model_weights.npz")

    scaler_data = {
        "mean": scaler.mean_.tolist(),
        "scale": scaler.scale_.tolist(),
    }
    with open(output_dir / "aqi_scaler.json", "w", encoding="utf-8") as fh:
        json.dump(scaler_data, fh, indent=2)
    log.info("   ✓ %s", output_dir / "aqi_scaler.json")

    calibration = {
        "architecture": [3, *list(HIDDEN_LAYERS), 1],
        "scaler_mean": scaler.mean_.tolist(),
        "scaler_scale": scaler.scale_.tolist(),
        **metrics,
    }
    with open(output_dir / "calibration.json", "w", encoding="utf-8") as fh:
        json.dump(calibration, fh, indent=2)
    log.info("   ✓ %s", output_dir / "calibration.json")


# ---------------------------------------------------------------------------
# Entry point
# ---------------------------------------------------------------------------

def main() -> None:
    """End-to-end training pipeline."""
    log.info("🚀 AQI Model Training Pipeline")
    log.info("================================")

    # Load or generate data
    if USE_REAL_DATA:
        log.info("📂 Loading real sensor data from %s ...", REAL_DATA_PATH)
        df = load_real_data(REAL_DATA_PATH)
    else:
        log.info("📐 Generating %d synthetic samples ...", N_SAMPLES)
        df = generate_synthetic_data(N_SAMPLES, RANDOM_SEED)
        log.info(
            "   ✓ AQI range: %.1f – %.1f",
            df["aqi"].min(),
            df["aqi"].max(),
        )

    # Train
    model, scaler, metrics = train_model(
        df,
        hidden_layers=HIDDEN_LAYERS,
        max_iter=MAX_ITER,
        alpha=ALPHA,
        seed=RANDOM_SEED,
    )

    # Save
    log.info("💾 Saving outputs to %s ...", GENERATED_DIR)
    save_outputs(model, scaler, metrics, GENERATED_DIR)

    log.info("✅ Training complete!")


if __name__ == "__main__":
    main()
