#!/usr/bin/env python3
"""Draw the surfaces that every model shares: painted plates, bare metal, rock and cloth.

Run: python3 art-source/models/surface.py

Writes game/art/surface/surface.png, five squares below each other, in the order of LAYERS.
Each covers 4 by 4 metres and repeats without a seam. Red and green hold the slope of the
bumps, blue makes the paint darker or lighter, and alpha shows where paint has chipped off.
The colour itself always comes from the palette. From the closest zoom a metre is about 18
pixels wide, so anything narrower than 5 centimetres would never be seen.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from repaint import ART  # noqa: E402

SIZE = 512
METRE = SIZE / 4
LAYERS = ["paint", "metal", "rock", "cloth", "plates"]


def noise(seed: int, rough: float, *, stretch: tuple[float, float] = (1, 1), low: float = 1) -> np.ndarray:
    """Cloudy noise that repeats, from about -2 to 2. A higher `rough` makes it smoother, `low` drops the largest clouds."""
    y, x = np.meshgrid(np.fft.fftfreq(SIZE) * SIZE * stretch[1], np.fft.fftfreq(SIZE) * SIZE * stretch[0], indexing="ij")
    far = np.hypot(x, y)
    wave = np.fft.fft2(np.random.default_rng(seed).standard_normal((SIZE, SIZE)))
    field = np.fft.ifft2(np.where(far < low, 0, wave / np.maximum(far, 1) ** rough)).real
    return (field - field.mean()) / field.std()


def step(low: float, high: float, values: np.ndarray) -> np.ndarray:
    part = np.clip((values - low) / (high - low), 0, 1)
    return part * part * (3 - 2 * part)


def panels(cells: list[tuple[int, int, int, int]], unit: float, seed: int) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """For every pixel: how far it is from the edge of its panel and from the panel's top, in metres, and the panel's own tone."""
    edge, top, tone = (np.zeros((SIZE, SIZE)) for _ in range(3))
    tones = np.random.default_rng(seed).permutation(np.linspace(-1, 1, len(cells)))
    ys, xs = np.mgrid[0:SIZE, 0:SIZE] + 0.5
    for (left, up, wide, high), own in zip(cells, tones, strict=True):
        px, py = (xs / METRE - left * unit) % 4, (ys / METRE - up * unit) % 4
        inside = (px >= 0) & (py >= 0) & (px < wide * unit) & (py < high * unit)
        near = np.minimum(np.minimum(px, wide * unit - px), np.minimum(py, high * unit - py))
        edge[inside], top[inside], tone[inside] = near[inside], py[inside], own
    return edge, top, tone


def finish(height: np.ndarray, shade: np.ndarray, chipped: np.ndarray) -> np.ndarray:
    """Packs a height in metres, a shade around 0 and the chipped places into the four channels."""
    across = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * METRE / 2
    down = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * METRE / 2
    long = np.sqrt(across**2 + down**2 + 1)
    shade = shade - shade.mean()
    parts = [0.5 - across / long / 2, 0.5 + down / long / 2, 0.5 + shade / 2, chipped]
    return (np.clip(np.stack(parts, -1), 0, 1) * 255).round().astype(np.uint8)


def plates() -> np.ndarray:
    """Painted plates of different sizes, with joints, bolts, dirt that ran down, and paint chipped along the edges."""
    cells = [(0, 0, 3, 2), (3, 0, 2, 3), (5, 0, 3, 2), (0, 2, 3, 3), (5, 2, 1, 3), (6, 2, 2, 3), (3, 3, 2, 2), (0, 5, 2, 3), (2, 5, 3, 3), (5, 5, 3, 3)]
    edge, top, tone = panels(cells, 0.5, 4)
    fine, clouds = noise(1, 0.9, low=6), noise(2, 1.6)
    runs = noise(3, 1.2, stretch=(1, 9))
    joint = 1 - step(0.025, 0.06, edge)
    bolt = (abs(edge - 0.14) < 0.035) & (np.cos(np.arange(SIZE) / SIZE * 2 * np.pi * 16)[None] > 0.86) & (np.cos(np.arange(SIZE) / SIZE * 2 * np.pi * 16)[:, None] > 0.86)
    chipped = step(1.75, 1.95, noise(5, 1.7, low=5) + 1.1 * np.exp(-edge / 0.09) + 0.25 * fine)
    dirt = step(0.3, 1.6, runs) * np.exp(-top / 0.7)
    height = -0.03 * joint + 0.02 * bolt - 0.006 * chipped + 0.0015 * fine
    return finish(height, 0.13 * tone - 0.6 * joint - 0.24 * dirt + 0.05 * clouds + 0.03 * fine + 0.2 * bolt, chipped)


def paint() -> np.ndarray:
    """Painted steel without joints, for beams and small parts: a little dirt, soft blotches and chipped spots."""
    fine, clouds = noise(41, 0.9, low=6), noise(42, 1.7, low=2)
    runs = noise(43, 1.2, stretch=(1, 7), low=2)
    chipped = step(2.0, 2.2, noise(44, 1.6, low=5) + 0.2 * fine)
    return finish(-0.008 * chipped + 0.002 * fine + 0.004 * clouds, 0.09 * clouds + 0.03 * fine - 0.1 * step(0.5, 1.8, runs), chipped)


def metal() -> np.ndarray:
    """Heavy bare plates in rows, scratched and stained, with a raised rib in every other row."""
    cells = [(left + row % 2, row, 2, 1) for row in range(4) for left in (0, 2)]
    edge, top, tone = panels(cells, 1.0, 7)
    fine, clouds = noise(11, 0.8, low=8), noise(12, 1.5)
    scratch = noise(13, 0.7, stretch=(6, 1), low=10)
    joint = 1 - step(0.03, 0.07, edge)
    rib = step(0.1, 0.13, edge) * step(0.6, 0.7, np.cos(np.arange(SIZE) / SIZE * 2 * np.pi * 10))[None]
    chipped = step(1.3, 1.9, scratch + 0.4 * clouds)
    height = -0.035 * joint + 0.025 * rib + 0.002 * fine
    return finish(height, 0.12 * tone - 0.6 * joint + 0.1 * rib + 0.14 * clouds + 0.05 * scratch, 0.6 * chipped)


def rock() -> np.ndarray:
    """Broken rock: flat faces that meet in cracks."""
    random = np.random.default_rng(21)
    points = random.uniform(0, 4, (26, 2))
    lean = random.normal(0, 0.16, (26, 2))
    tones = random.uniform(-1, 1, 26)
    ys, xs = (np.mgrid[0:SIZE, 0:SIZE] + 0.5) / METRE
    fine, clouds = noise(22, 1.9, low=3), noise(23, 2.2)
    dx = (xs[..., None] + 0.07 * fine[..., None] - points[:, 0] + 2) % 4 - 2
    dy = (ys[..., None] + 0.07 * clouds[..., None] - points[:, 1] + 2) % 4 - 2
    far = np.hypot(dx, dy)
    order = far.argsort(-1)
    first, second = (np.take_along_axis(far, order[..., [n]], -1)[..., 0] for n in (0, 1))
    own = order[..., 0]
    crack = 1 - step(0.02, 0.1, second - first)
    slope = np.take_along_axis(dx, own[..., None], -1)[..., 0] * lean[own, 0] + np.take_along_axis(dy, own[..., None], -1)[..., 0] * lean[own, 1]
    return finish(slope - 0.05 * crack + 0.012 * fine, 0.16 * tones[own] - 0.45 * crack + 0.08 * fine + 0.08 * clouds, np.zeros_like(fine))


def cloth() -> np.ndarray:
    """Quilted cloth for suits and covers: soft folds across, with seams."""
    fine, clouds = noise(31, 1.1, low=5), noise(32, 1.8)
    rows = (np.arange(SIZE) / SIZE * 16)[:, None] + 0.1 * clouds
    puff = np.sqrt(np.abs(np.sin(np.pi * rows)))
    return finish(0.05 * puff + 0.004 * fine, 0.3 * (puff - 0.8) + 0.06 * clouds + 0.03 * fine, np.zeros_like(fine))


if __name__ == "__main__":
    target = ART / "surface" / "surface.png"
    target.parent.mkdir(exist_ok=True)
    Image.fromarray(np.concatenate([globals()[name]() for name in LAYERS]), "RGBA").save(target, optimize=True)
    print(f"{target.name}: {target.stat().st_size // 1024} KB")
