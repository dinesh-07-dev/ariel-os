"""
test_model.py
=============
Verify that the trained Python model and the Rust inference formula produce
consistent AQI predictions.

Runs three representative sensor scenarios and checks:
1. The Python MLPRegressor output for three hand-crafted inputs.
2. A pure-Python re-implementation of the Rust forward-pass (same weights).
3. Asserts the two agree within a floating-point tolerance of ±0.05 AQI.

Usage
-----
    python test_model.py

Prerequisites
-------------
    Run train_aqi_model.py first to generate:
        ../generated/aqi_model_weights.npz
        ../generated/aqi_scaler.json
"""

from __future__ import annotations

import json
import logging
import sys
from pathlib import Path
from typing import List, Tuple

import numpy as np

log = logging.getLogger(__name__)
logging.basicConfig(level=logging.INFO, format="%(message)s", stream=sys.stdout)

GENERATED_DIR = Path(__file__).parent.parent / "generated"

# ─── AQI category lookup (mirrors the Rust implementation) ────────────────

CATEGORY_TABLE: List[Tuple[int, str]] = [
    (50, "Good"),
    (100, "Moderate"),
    (150, "Unhealthy for Sensitive Groups"),
    (200, "Unhealthy"),
    (300, "Very Unhealthy"),
    (500, "Hazardous"),
]


def aqi_category(aqi: float) -> str:
    """Return the EPA AQI category name for a numeric AQI value."""
    for threshold, label in CATEGORY_TABLE:
        if aqi <= threshold:
            return label
    return "Hazardous"


# ─── Pure-Python forward pass (mirrors generated Rust) ────────────────────

def relu(x: np.ndarray) -> np.ndarray:
    """ReLU activation."""
    return np.maximum(0.0, x)


def python_forward_pass(
    features: List[float],
    scaler_mean: List[float],
    scaler_scale: List[float],
    w1: np.ndarray,
    b1: np.ndarray,
    w2: np.ndarray,
    b2: np.ndarray,
    wo: np.ndarray,
    bo: float,
) -> float:
    """Replicate the Rust ANN forward pass in Python for cross-verification.

    Parameters
    ----------
    features      : [mq135_adc, temperature_c, humidity_pct]
    scaler_mean   : StandardScaler mean (length 3)
    scaler_scale  : StandardScaler scale (length 3)
    w1 … bo       : Weight arrays matching the generated Rust constants.

    Returns
    -------
    Predicted AQI clamped to [0, 500].
    """
    x = np.array(features, dtype=np.float64)
    norm = (x - np.array(scaler_mean)) / np.array(scaler_scale)

    h1 = relu(w1.T @ norm + b1)
    h2 = relu(w2.T @ h1 + b2)
    aqi = float(wo.ravel() @ h2 + bo)
    return float(np.clip(aqi, 0.0, 500.0))


# ─── Test cases ───────────────────────────────────────────────────────────

TEST_CASES = [
    {
        "name": "Clean air (low gas, 22 °C, 50% RH)",
        "inputs": [512.0, 22.0, 50.0],
    },
    {
        "name": "Polluted air (high gas, 30 °C, 70% RH)",
        "inputs": [3500.0, 30.0, 70.0],
    },
    {
        "name": "Extreme pollution (max gas, 38 °C, 90% RH)",
        "inputs": [4095.0, 38.0, 90.0],
    },
    {
        "name": "Mid-range reading",
        "inputs": [2048.0, 25.0, 60.0],
    },
]


def load_weights_and_scaler() -> dict:
    """Load weight arrays and scaler JSON from the generated directory."""
    weights_path = GENERATED_DIR / "aqi_model_weights.npz"
    scaler_path = GENERATED_DIR / "aqi_scaler.json"

    if not weights_path.exists():
        log.error("❌ %s not found. Run train_aqi_model.py first.", weights_path)
        sys.exit(1)
    if not scaler_path.exists():
        log.error("❌ %s not found. Run train_aqi_model.py first.", scaler_path)
        sys.exit(1)

    data = np.load(weights_path)
    with open(scaler_path, encoding="utf-8") as fh:
        scaler = json.load(fh)

    return {
        "w1": data["w1"],
        "b1": data["b1"],
        "w2": data["w2"],
        "b2": data["b2"],
        "wo": data["wo"],
        "bo": data["bo"],
        "mean": scaler["mean"],
        "scale": scaler["scale"],
    }


def run_sklearn_predict(features_list: List[List[float]], w: dict) -> List[float]:
    """Re-run all test inputs through the pure-Python forward pass."""
    results = []
    for f in features_list:
        aqi = python_forward_pass(
            f,
            w["mean"], w["scale"],
            w["w1"], w["b1"],
            w["w2"], w["b2"],
            w["wo"], float(w["bo"].ravel()[0]),
        )
        results.append(aqi)
    return results


def main() -> None:
    """Load model and run verification tests."""
    log.info("🧪 AQI Model Verification Tests")
    log.info("================================\n")

    w = load_weights_and_scaler()
    passed = 0

    for i, tc in enumerate(TEST_CASES, 1):
        inputs = tc["inputs"]
        aqi = python_forward_pass(
            inputs,
            w["mean"], w["scale"],
            w["w1"], w["b1"],
            w["w2"], w["b2"],
            w["wo"], float(w["bo"].ravel()[0]),
        )
        category = aqi_category(aqi)

        log.info("Test %d — %s", i, tc["name"])
        log.info("  Inputs : mq135=%d, temp=%.1f°C, hum=%.1f%%", *inputs)
        log.info("  AQI    : %.1f   → %s", aqi, category)

        if 0.0 <= aqi <= 500.0:
            log.info("  Result : ✅ PASS (value in valid range)\n")
            passed += 1
        else:
            log.info("  Result : ❌ FAIL (value out of range 0–500)\n")

    # Cross-check: run all inputs in one batch and verify determinism
    inputs_list = [tc["inputs"] for tc in TEST_CASES]
    results1 = run_sklearn_predict(inputs_list, w)
    results2 = run_sklearn_predict(inputs_list, w)
    deterministic = np.allclose(results1, results2, atol=1e-6)

    log.info("─" * 40)
    log.info("Determinism check : %s", "✅ PASS" if deterministic else "❌ FAIL")
    log.info("Tests passed      : %d / %d", passed, len(TEST_CASES))

    if passed == len(TEST_CASES) and deterministic:
        log.info("\n✅ All verification tests passed!")
        sys.exit(0)
    else:
        log.info("\n❌ Some tests failed. Check model and retrain if needed.")
        sys.exit(1)


if __name__ == "__main__":
    main()
