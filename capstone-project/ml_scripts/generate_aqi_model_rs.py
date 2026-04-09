"""
generate_aqi_model_rs.py
========================
Standalone end-to-end generator: trains a fresh ANN model in memory and
immediately writes the Rust source file without saving intermediate .npz files.

Useful for CI pipelines or when you just want the Rust file in one command.

Usage
-----
    python generate_aqi_model_rs.py [--output PATH] [--samples N] [--seed S]

Default output: ../../examples/aqi-monitor/src/aqi_model.rs
"""

from __future__ import annotations

import argparse
import logging
import sys
from pathlib import Path

import numpy as np
from sklearn.neural_network import MLPRegressor
from sklearn.preprocessing import StandardScaler

# Reuse helpers from sibling modules when invoked as a script
sys.path.insert(0, str(Path(__file__).parent))
from train_aqi_model import generate_synthetic_data
from weights_to_rust import generate_rust_module

log = logging.getLogger(__name__)
logging.basicConfig(level=logging.INFO, format="%(message)s", stream=sys.stdout)

DEFAULT_OUTPUT = str(
    Path(__file__).parent.parent.parent
    / "examples"
    / "aqi-monitor"
    / "src"
    / "aqi_model.rs"
)


def parse_args() -> argparse.Namespace:
    """Parse command-line arguments."""
    p = argparse.ArgumentParser(
        description="Train AQI model and generate Rust source in one step."
    )
    p.add_argument("--output", default=DEFAULT_OUTPUT, help="Output .rs file path")
    p.add_argument("--samples", type=int, default=5000, help="Training sample count")
    p.add_argument("--seed", type=int, default=42, help="Random seed")
    p.add_argument(
        "--max-iter", type=int, default=500, help="Max MLPRegressor iterations"
    )
    return p.parse_args()


def train_in_memory(
    n_samples: int,
    seed: int,
    max_iter: int,
) -> tuple[MLPRegressor, StandardScaler]:
    """Generate data, normalise, and train an MLPRegressor in memory.

    Parameters
    ----------
    n_samples : Number of synthetic training samples.
    seed      : Random seed for reproducibility.
    max_iter  : Maximum training iterations.

    Returns
    -------
    Tuple of (trained model, fitted scaler).
    """
    df = generate_synthetic_data(n_samples, seed)

    X = df[["mq135_raw", "temperature", "humidity"]].to_numpy(dtype=np.float32)
    y = df["aqi"].to_numpy(dtype=np.float32)

    scaler = StandardScaler()
    X_scaled = scaler.fit_transform(X)

    model = MLPRegressor(
        hidden_layer_sizes=(12, 6),
        activation="relu",
        solver="lbfgs",
        alpha=1e-4,
        max_iter=max_iter,
        random_state=seed,
    )
    model.fit(X_scaled, y)

    r2 = model.score(X_scaled, y)
    log.info("   Train R²: %.4f", r2)

    return model, scaler


def main() -> None:
    """End-to-end: generate data → train → emit Rust source."""
    args = parse_args()

    log.info("🚀 Standalone AQI Rust code generator")
    log.info("======================================")
    log.info("📐 Generating %d samples (seed=%d) ...", args.samples, args.seed)
    log.info("🤖 Training (3 → 12 → 6 → 1, max_iter=%d) ...", args.max_iter)

    model, scaler = train_in_memory(args.samples, args.seed, args.max_iter)

    w1, b1 = model.coefs_[0], model.intercepts_[0]
    w2, b2 = model.coefs_[1], model.intercepts_[1]
    wo, bo = model.coefs_[2], model.intercepts_[2]

    rust_src = generate_rust_module(
        w1, b1, w2, b2, wo, bo,
        scaler.mean_.tolist(),
        scaler.scale_.tolist(),
    )

    out_path = Path(args.output)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(rust_src, encoding="utf-8")

    log.info("✅ Generated: %s", out_path)
    log.info("   W1: %s  W2: %s  Wo: %s", w1.shape, w2.shape, wo.shape)


if __name__ == "__main__":
    main()
