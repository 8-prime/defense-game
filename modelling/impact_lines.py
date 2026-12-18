"""Draws assets/impact_lines.png: the speed lines behind an enemy that got hit.

Four columns of variations. Top row: a hit, with the bullet flying to the right.
Bottom row: a kill, bursting to all sides. White on black, coloured in the game.

Run with: python3 modelling/impact_lines.py (needs numpy and Pillow)
"""

from pathlib import Path

import numpy as np
from PIL import Image

CELL = 256
OVERSAMPLE = 4
COLUMNS = 4

size = CELL * OVERSAMPLE
axis = (np.arange(size) + 0.5) / size * 2 - 1
x, y = np.meshgrid(axis, axis)
radius = np.hypot(x, y)
angle = np.arctan2(y, x)
rng = np.random.default_rng(7)


def line(cell, at, inner, outer, width):
    """A needle pointing away from the middle: thickest near its inner end, sharp at both."""
    along = (radius - inner) / (outer - inner)
    inside = (along > 0) & (along < 1)
    t = np.clip(along, 0, 1)
    half_width = width * np.where(t < 0.2, t / 0.2, (1 - t) / 0.8)
    off = np.abs(np.angle(np.exp(1j * (angle - at)))) * radius
    cell[inside & (off < half_width)] = 1.0


def hit():
    cell = np.zeros((size, size))
    for _ in range(13):  # Out the far side, along the shot.
        at = rng.normal(0, 0.33)
        line(cell, at, rng.uniform(0.3, 0.42), rng.uniform(0.55, 0.97), rng.uniform(0.012, 0.034))
    for _ in range(8):  # Back towards the gun.
        at = np.pi + rng.normal(0, 0.5)
        line(cell, at, rng.uniform(0.32, 0.42), rng.uniform(0.5, 0.72), rng.uniform(0.01, 0.022))
    return cell


def kill():
    cell = np.zeros((size, size))
    count = 46
    for i in range(count):
        at = (i + rng.uniform(-0.45, 0.45)) / count * 2 * np.pi
        long = rng.random() < 0.35
        outer = rng.uniform(0.75, 0.98) if long else rng.uniform(0.38, 0.65)
        width = rng.uniform(0.016, 0.034) if long else rng.uniform(0.008, 0.02)
        line(cell, at, rng.uniform(0.2, 0.3), outer, width)
    return cell


rows = [np.hstack([draw() for _ in range(COLUMNS)]) for draw in (hit, kill)]
sheet = np.vstack(rows)
sheet = sheet.reshape(2 * CELL, OVERSAMPLE, COLUMNS * CELL, OVERSAMPLE).mean(axis=(1, 3))
out = Path(__file__).parent.parent / "assets" / "impact_lines.png"
Image.fromarray((sheet * 255).round().astype(np.uint8)).convert("RGB").save(out, optimize=True)
