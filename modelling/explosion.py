"""Renders assets/explosion_1.png to explosion_3.png: the blast of a shell hitting the ground.

Each sheet is one explosion as 6x6 frames, read row by row. It ends while the last of the
fire still burns; the game fades that out. The three sheets are the same simulation, turned
around the vertical axis. `explosion.blend` holds all of them as one animation: frames 1-36
are the first sheet, 37-72 the second, 73-108 the third.

The colours are already multiplied with alpha, so the game has to use
`AlphaMode::Premultiplied`.

Run with: blender -b modelling/explosion.blend -P modelling/explosion.py
"""

import struct
import tempfile
import zlib
from pathlib import Path

import bpy
import numpy as np

GRID = 6
SHEETS = 3
ASSETS = Path(__file__).resolve().parent.parent / "assets"


def use_gpu():
    preferences = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA", "HIP", "ONEAPI", "METAL"):
        try:
            preferences.compute_device_type = kind
        except TypeError:  # Not available on this system.
            continue
        preferences.get_devices()
        if any(device.type == kind for device in preferences.devices):
            for device in preferences.devices:
                device.use = device.type == kind
            return


def load(path):
    """A rendered frame: linear, premultiplied, top row first."""
    image = bpy.data.images.load(str(path))
    width, height = image.size
    pixels = np.empty(width * height * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    bpy.data.images.remove(image)
    return pixels.reshape(height, width, 4)[::-1]


def to_srgb(linear):
    linear = np.clip(linear, 0, 1)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)


def write_png(path, pixels):
    """Written by hand, as Blender would divide the colours by alpha again."""

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    height, width, _ = pixels.shape
    rows = np.zeros((height, 1 + width * 4), dtype=np.uint8)
    rows[:, 1:] = pixels.reshape(height, -1)
    # Store each row as the difference to the one above, which compresses better.
    rows[1:, 1:] -= pixels.reshape(height, -1)[:-1]
    rows[1:, 0] = 2
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
        + chunk(b"sRGB", b"\0")
        + chunk(b"IDAT", zlib.compress(rows.tobytes(), 9))
        + chunk(b"IEND", b"")
    )


use_gpu()
with tempfile.TemporaryDirectory() as folder:
    scene = bpy.context.scene
    scene.render.filepath = f"{folder}/"
    bpy.ops.render.render(animation=True)
    frames = [load(path) for path in sorted(Path(folder).glob("*.exr"))]

assert len(frames) == GRID * GRID * SHEETS, f"rendered {len(frames)} frames"
for sheet in range(SHEETS):
    cells = frames[sheet * GRID * GRID :][: GRID * GRID]
    pixels = np.vstack([np.hstack(cells[row * GRID :][:GRID]) for row in range(GRID)])
    pixels[..., :3] = to_srgb(pixels[..., :3])
    pixels = (np.clip(pixels, 0, 1) * 255 + 0.5).astype(np.uint8)
    write_png(ASSETS / f"explosion_{sheet + 1}.png", pixels)
