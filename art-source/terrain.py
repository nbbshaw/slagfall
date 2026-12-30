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


def glass() -> np.ndarray:
    """Large, smooth shards. A few catch the light along one side."""
    owner, edge = cells(25, 21)
    random = np.random.default_rng(22)
    across, down = np.meshgrid(np.arange(SIZE), np.arange(SIZE))
    # Each shard has its own flat shade and a thin, straight glint.
    shade = random.uniform(0.1, 0.35, 25)[owner]
    glint = (across + down * random.choice([-1, 1], 25)[owner]) * 8 / SIZE % 1
    return np.where(glint < 0.05, 0.75, shade) * np.clip(edge / 0.15, 0, 1)


def molten_slag() -> np.ndarray:
    """Dark plates of crust, adrift on what still glows between them."""
    _, edge = cells(64, 31)
    edge = edge + waves([(6, 4, 0.12, 0.2), (-5, 8, 0.12, 0.6)])
    return np.clip(1 - (edge - 0.03) / 0.13, 0, 1)


def fungus() -> np.ndarray:
    """Round caps of many sizes in loose clumps, each with a dark ring."""
    random = np.random.default_rng(41)
    at = (np.stack(np.meshgrid(np.arange(SIZE), np.arange(SIZE)), -1) + 0.5) * METRES / SIZE
    clumps = random.uniform(0, METRES, (26, 2))
    centres = np.repeat(clumps, 7, axis=0) + random.normal(0, 3, (26 * 7, 2))
    sheet = np.full((SIZE, SIZE), 0.15)
    for centre, radius in zip(centres, random.uniform(0.5, 2, len(centres)), strict=True):
        # The shortest way round, so that caps wrap over the sides.
        away = np.linalg.norm((at - centre + METRES / 2) % METRES - METRES / 2, axis=2) / radius
        cap = np.where((away > 0.45) & (away < 0.65), 0.45, 1) * np.where(away > 0.88, 0, 1)
        sheet = np.where(away < 1, cap, sheet)
    return sheet


def ice() -> np.ndarray:
    """A smooth sheet with long, pale cracks that cross each other."""
    lines = np.zeros((SIZE, SIZE))
    across, down = np.meshgrid(np.arange(SIZE) / SIZE, np.arange(SIZE) / SIZE)
    bend = waves([(1, 2, 0.05, 0.1), (3, -2, 0.03, 0.5)])
    for x, y, start in [(1, 2, 0.1), (1, 2, 0.45), (-3, 1, 0.3), (-3, 1, 0.8), (2, -1, 0.6)]:
        # Metres from the nearest crack in this direction.
        away = np.abs((x * across + y * down + start + bend + 0.5) % 1 - 0.5) * METRES / np.hypot(x, y)
        lines = np.maximum(lines, np.clip(1 - away / 0.3, 0, 1))
    return 0.08 + 0.5 * lines


def ruin() -> np.ndarray:
    """Square floor plates, some missing, with a heavier wall line around every fourth."""
    metres = np.arange(SIZE) * METRES / SIZE
    across, down = np.meshgrid(metres, metres)
    plate = np.random.default_rng(51).choice([0.3, 0.75, 0.85, 1.0], (16, 16), p=[0.15, 0.3, 0.3, 0.25])
    shade = plate[(down // 4).astype(int), (across // 4).astype(int)]
    seam = np.minimum(np.minimum(across % 4, 4 - across % 4), np.minimum(down % 4, 4 - down % 4))
    wall = np.minimum(np.minimum(across % 16, 16 - across % 16), np.minimum(down % 16, 16 - down % 16))
    return shade * np.clip((seam - 0.05) / 0.15, 0, 1) * np.clip((wall - 0.5) / 0.15, 0, 1)


def main() -> None:
    sheet = np.vstack([dust(), rock(), old_slag(), glass(), molten_slag(), fungus(), ice(), ruin()])
    TARGET.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray((sheet * 255).round().astype("u1")).save(TARGET, optimize=True)
    print(f"{TARGET.name}: {TARGET.stat().st_size / 1000:.0f} kB")


if __name__ == "__main__":
    main()
