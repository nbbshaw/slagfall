#!/usr/bin/env python3
"""Draw the ground patterns for game/art/terrain/patterns.png.

Run: python3 art-source/terrain.py

The picture is a stack of square patterns, one for each kind of ground, from the
top down in the order of the planet generator's ground numbers. Each one is grey:
black becomes the ground's dark colour in the game and white its light colour.
They repeat without a seam. After adding one, raise slices/vertical in
patterns.png.import and KINDS in land.gdshader. The colours are in game/art/terrain/land_material.gd.

Needs numpy and Pillow.
"""

from pathlib import Path

import numpy as np
from PIL import Image

TARGET = Path(__file__).resolve().parent.parent / "game" / "art" / "terrain" / "patterns.png"
SIZE = 512
# A pattern repeats every 64 metres, which is 16 map tiles.
METRES = 64


def cells(count: int, seed: int) -> tuple[np.ndarray, np.ndarray]:
    """Splits the square into cells. Gives each pixel its cell and its metres to the cell's edge."""
    random = np.random.default_rng(seed)
    side = round(count**0.5)
    corner = np.stack(np.meshgrid(np.arange(side), np.arange(side)), -1).reshape(-1, 2)
    centres = (corner + random.uniform(0.1, 0.9, corner.shape)) * METRES / side
    # Copies on every side make the pattern wrap around.
    shifts = np.array([(x, y) for y in (-1, 0, 1) for x in (-1, 0, 1)]) * METRES
    points = (centres[None] + shifts[:, None]).reshape(-1, 2)
    near = np.all((points > -METRES / 4) & (points < METRES * 5 / 4), axis=1)
    names, points = np.tile(np.arange(len(centres)), 9)[near], points[near]
    at = (np.stack(np.meshgrid(np.arange(SIZE), np.arange(SIZE)), -1) + 0.5) * METRES / SIZE
    owner = np.empty((SIZE, SIZE), int)
    edge = np.empty((SIZE, SIZE))
    for row in range(SIZE):
        away = np.linalg.norm(at[row][:, None] - points, axis=2)
        first = away.argmin(1)
        # The edge between two cells is halfway between their centres.
        gap = np.linalg.norm(points - points[first][:, None], axis=2)
        own = away[np.arange(SIZE), first][:, None]
        to_edge = np.full_like(gap, np.inf)
        np.divide(away**2 - own**2, 2 * gap, out=to_edge, where=gap > 0)
        edge[row] = to_edge.min(1)
        owner[row] = names[first]
    return owner, edge


def waves(parts: list[tuple[int, int, float, float]]) -> np.ndarray:
    """Adds up waves, each with whole turns across and down, a size and a starting point."""
    across, down = np.meshgrid(np.arange(SIZE) / SIZE, np.arange(SIZE) / SIZE)
    return sum(size * np.sin(2 * np.pi * (x * across + y * down + start)) for x, y, size, start in parts)


def dust() -> np.ndarray:
    """Long, soft ripples left by the wind."""
    bend = waves([(2, 1, 0.4, 0.1), (-1, 3, 0.25, 0.4), (4, 2, 0.12, 0.7)])
    down = np.arange(SIZE)[:, None] / SIZE
    ripple = (down * 18 + np.arange(SIZE) / SIZE * 3 + bend) % 1
    # Each ripple has a long lit side and a short dark one.
    shape = np.where(ripple < 0.8, ripple / 0.8, (1 - ripple) / 0.2)
    strength = 0.5 + 0.5 * waves([(1, 2, 0.6, 0.3), (3, -1, 0.4, 0.8)])
    return 1 - 0.55 * strength * (1 - shape)


def rock() -> np.ndarray:
    """Broken slabs, each a slightly different grey. The cracks between them open and close."""
    owner, edge = cells(144, 5)
    shade = np.random.default_rng(6).choice([0.55, 0.7, 0.85, 1.0], 144)[owner]
    crack = np.clip((edge - 0.08) / 0.2, 0, 1)
    open_ = np.clip(0.5 + 1.2 * waves([(3, 2, 0.6, 0.2), (-2, 5, 0.6, 0.5), (6, -4, 0.4, 0.9)]), 0.15, 1)
    return shade * (1 - open_ * (1 - crack))


def old_slag() -> np.ndarray:
    """Dark, rounded crusts with a pale rim, wrinkled where they once flowed."""
    _, edge = cells(36, 11)
    edge = edge + waves([(5, 3, 0.3, 0.2), (-4, 7, 0.3, 0.6)])
    rim = np.clip(1 - np.abs(edge - 0.9) / 0.35, 0, 1)
    wrinkle = np.clip(1 - np.abs((edge - 0.9) % 1.3 - 0.65) / 0.2, 0, 1) * np.clip(1 - (edge - 0.9) / 3.5, 0, 1)
    return np.maximum(rim, 0.45 * wrinkle * (edge > 0.9))


def main() -> None:
    sheet = np.vstack([dust(), rock(), old_slag()])
    TARGET.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray((sheet * 255).round().astype("u1")).save(TARGET, optimize=True)
    print(f"{TARGET.name}: {TARGET.stat().st_size / 1000:.0f} kB")


if __name__ == "__main__":
    main()
