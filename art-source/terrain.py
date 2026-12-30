#!/usr/bin/env python3
"""Draw the ground patterns for game/art/terrain/patterns.png.

Run: python3 art-source/terrain.py

The picture is a stack of square patterns, one for each kind of ground, from the
top down in the order of the planet generator's ground numbers. Each one is grey:
black becomes the ground's dark colour in the game and white its light colour.
They repeat without a seam. Light and shadow are drawn in, from the direction of the
game's sun, because the ground fills the screen and working them out there would cost a
phone too much. After adding one, raise slices/vertical in
patterns.png.import and KINDS in land.gdshader. The colours are in game/art/terrain/land_material.gd.

Needs numpy and Pillow.
"""

from pathlib import Path

import numpy as np
from PIL import Image

TARGET = Path(__file__).resolve().parent.parent / "game" / "art" / "terrain" / "patterns.png"
SIZE = 1024
# A pattern repeats every 64 metres, which is 16 map tiles.
METRES = 64
# Towards the sun: across, down the picture and up. GroundLight has the same one.
SUN = (-0.750, 0.280, 0.600)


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


def noise(seed: int, metres: float, slope: float = 1.0, stretch: tuple[float, float] = (1, 1)) -> np.ndarray:
    """Uneven ground from -1 to 1 that wraps around. Metres is the size of its largest lumps.

    A higher slope gives smoother lumps. Stretch makes them longer across or down.
    """
    random = np.random.default_rng(seed)
    across, down = np.meshgrid(np.fft.fftfreq(SIZE, 1 / SIZE), np.fft.fftfreq(SIZE, 1 / SIZE))
    turns = np.hypot(across * stretch[0], down * stretch[1])
    lowest = METRES / metres
    strength = np.where(turns >= lowest, np.maximum(turns, 1) ** -(slope + 1), 0)
    lumps = np.fft.ifft2(np.fft.fft2(random.normal(size=(SIZE, SIZE))) * strength).real
    return np.clip(lumps / (2.5 * lumps.std()), -1, 1)


def step(value: np.ndarray, start: float, end: float) -> np.ndarray:
    """0 before the start, 1 after the end, and smooth between them."""
    part = np.clip((value - start) / (end - start), 0, 1)
    return part * part * (3 - 2 * part)


def lit(shade: np.ndarray, height: np.ndarray, mean: float, depth: float = 1.0) -> np.ndarray:
    """Lights a shade by its height in metres, and keeps its average, so that the ground stays dark enough."""
    metre = METRES / SIZE
    right = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * metre)
    below = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / (2 * metre)
    light = (SUN[2] - SUN[0] * right - SUN[1] * below) / np.sqrt(1 + right**2 + below**2) / SUN[2]
    # Hollows are darker than their surroundings.
    around = np.fft.ifft2(np.fft.fft2(height) * _blur(0.5)).real
    hollow = np.clip(1 + 1.6 * (height - around), 0.45, 1.15)
    picture = shade * np.clip(1 + depth * (light * hollow - 1), 0.15, 1.7)
    for _ in range(4):
        picture = np.clip(picture * mean / picture.mean(), 0, 1)
    return picture


def _blur(metres: float) -> np.ndarray:
    across, down = np.meshgrid(np.fft.fftfreq(SIZE, 1 / SIZE), np.fft.fftfreq(SIZE, 1 / SIZE))
    return np.exp(-2 * (np.pi * metres / METRES) ** 2 * (across**2 + down**2))


def stones(count: int, seed: int, smallest: float, largest: float, where: np.ndarray | None = None) -> np.ndarray:
    """The height of scattered stones. Where, from 0 to 1, thins them out."""
    random = np.random.default_rng(seed)
    height = np.zeros((SIZE, SIZE))
    pixels = SIZE / METRES
    for x, y, size, turn, long, chance in random.uniform(size=(count, 6)):
        column, row = int(x * SIZE), int(y * SIZE)
        if where is not None and chance > where[row, column]:
            continue
        # Mostly small ones.
        radius = smallest + (largest - smallest) * size**4
        reach = int(radius * 1.6 * pixels) + 2
        rows, columns = np.mgrid[-reach : reach + 1, -reach : reach + 1] / pixels
        turned = columns * np.cos(turn * 6.3) + rows * np.sin(turn * 6.3)
        other = rows * np.cos(turn * 6.3) - columns * np.sin(turn * 6.3)
        # A blunt corner between a diamond and a circle.
        away = (np.abs(turned / (1 + 0.5 * long)) ** 1.5 + np.abs(other) ** 1.5) ** (1 / 1.5) / radius
        place = np.ix_((row + np.arange(-reach, reach + 1)) % SIZE, (column + np.arange(-reach, reach + 1)) % SIZE)
        height[place] = np.maximum(height[place], radius * 0.7 * np.sqrt(np.clip(1 - away, 0, 1)))
    return height


def dust() -> np.ndarray:
    """Long, soft ripples left by the wind, with grit and small stones in the hollows."""
    bend = waves([(2, 1, 0.4, 0.1), (-1, 3, 0.25, 0.4), (4, 2, 0.12, 0.7)]) + 0.12 * noise(1, 5)
    down = np.arange(SIZE)[:, None] / SIZE
    ripple = (down * 18 + np.arange(SIZE) / SIZE * 3 + bend) % 1
    # Each ripple has a long lit side and a short dark one.
    shape = np.where(ripple < 0.8, ripple / 0.8, (1 - ripple) / 0.2)
    strength = np.clip(0.5 + 0.5 * waves([(1, 2, 0.6, 0.3), (3, -1, 0.4, 0.8)]), 0, 1)
    small = (down * 96 + np.arange(SIZE) / SIZE * 14 + bend * 5 + 0.5 * noise(2, 4)) % 1
    small = np.where(small < 0.7, small / 0.7, (1 - small) / 0.3) * step(noise(3, 14, 1.5), -0.2, 0.5)
    bare = step(noise(4, 12, 1.2), 0.1, 0.6)
    grit = stones(5200, 5, 0.06, 0.42, 0.12 + 0.88 * bare)
    height = 0.16 * strength * shape + 0.035 * small * (1 - bare) + 0.06 * noise(6, 1.2, 0.6) * (0.35 + bare) + grit
    shade = 1 - 0.4 * strength * (1 - shape) - 0.16 * bare + 0.07 * noise(7, 0.8, 0.2) + 0.08 * noise(8, 16, 1.4)
    shade = np.where(grit > 0.02, shade * 0.8, shade)
    return lit(shade, height, 0.627)


def rock() -> np.ndarray:
    """Broken slabs, each tilted its own way, with chipped edges. The cracks between them open and close."""
    rough = noise(11, 3, 0.9)
    owner, edge = cells(144, 5)
    edge = edge + 0.16 * rough
    random = np.random.default_rng(6)
    shade = random.choice([0.55, 0.7, 0.85, 1.0], 144)[owner]
    crack = step(edge, 0.05, 0.42)
    open_ = np.clip(0.5 + 1.2 * waves([(3, 2, 0.6, 0.2), (-2, 5, 0.6, 0.5), (6, -4, 0.4, 0.9)]), 0.15, 1)
    # Layers in the stone show as steps.
    layer = noise(12, 9, 1.3) * 5 + random.uniform(0, 1, 144)[owner] * 3
    steps = np.floor(layer) + step(layer % 1, 0.0, 0.16)
    hairline = step(np.abs(noise(13, 6, 0.9)), 0.0, 0.035)
    height = 0.32 * open_ * crack + 0.09 * steps + 0.13 * noise(14, 2, 0.75) + 0.05 * hairline
    height = height + stones(1500, 15, 0.07, 0.3, 1 - 0.85 * crack)
    shade = shade * (1 - 0.75 * open_ * (1 - crack)) * (0.8 + 0.2 * hairline) + 0.09 * noise(16, 1.5, 0.3)
    return lit(np.clip(shade, 0.02, 1.2), height, 0.488)


def old_slag() -> np.ndarray:
    """Dark, rounded crusts with a pale rim, folded like rope where they once flowed, and full of holes."""
    _, edge = cells(36, 11)
    edge = edge + waves([(5, 3, 0.3, 0.2), (-4, 7, 0.3, 0.6)]) + 0.35 * noise(21, 5, 1.1)
    rim = np.clip(1 - np.abs(edge - 0.9) / 0.35, 0, 1)
    flow = (edge - 0.9 + 0.12 * noise(22, 2)) % 0.62 / 0.62
    rope = np.sin(np.pi * flow) ** 0.6 * np.clip(1 - (edge - 0.9) / 3.6, 0, 1) * (edge > 0.9)
    holes = stones(2600, 23, 0.06, 0.26, step(edge, 1.2, 2.5) * 0.9 + 0.1)
    height = 0.45 * step(edge, 0.2, 1.6) + 0.13 * rope + 0.07 * noise(24, 1.5, 0.7) - 0.9 * holes
    shade = 0.14 + np.maximum(1.0 * rim, 0.26 * rope) + 0.08 * noise(25, 1, 0.3) - 0.12 * (holes > 0.02)
    return lit(np.clip(shade, 0.02, 1.1), height, 0.21, 0.9)


def glass() -> np.ndarray:
    """Large, smooth shards. A few catch the light along one side, and curved cracks spread from their corners."""
    owner, edge = cells(25, 21)
    random = np.random.default_rng(22)
    across, down = np.meshgrid(np.arange(SIZE), np.arange(SIZE))
    # Each shard has its own flat shade and a thin, straight glint.
    shade = random.uniform(0.1, 0.35, 25)[owner]
    lean = across + down * random.choice([-1, 1], 25)[owner]
    glint = lean * 8 / SIZE % 1
    # Broken glass has fine curved ridges, closest together at the edge.
    ridge = np.sin(2 * np.pi * np.sqrt(np.clip(edge, 0, None) + 0.05) * 9 + 5 * noise(26, 14, 1.6))
    near = np.clip(1 - edge / 2.6, 0, 1)
    split = 1 - step(np.abs(noise(27, 16, 1.4)), 0.0, 0.012)
    shine = 0.11 * noise(28, 12, 1.8) + 0.05 * step(ridge, 0.5, 1) * near
    crumbs = stones(2200, 29, 0.05, 0.26, np.clip(1.1 - edge / 0.9, 0.03, 1))
    picture = np.where(glint < 0.03, 0.8, np.where((glint > 0.05) & (glint < 0.06), 0.55, shade + shine))
    picture = np.maximum(picture, 0.42 * split) * step(edge, 0.02, 0.17)
    return lit(np.clip(picture + 0.35 * (crumbs > 0.02), 0, 1), 0.03 * ridge * near + crumbs, 0.238, 0.8)


def molten_slag() -> np.ndarray:
    """Dark, buckled plates of crust, adrift on what still glows between them."""
    _, edge = cells(64, 31)
    edge = edge + waves([(6, 4, 0.12, 0.2), (-5, 8, 0.12, 0.6)]) + 0.1 * noise(32, 2, 0.9)
    glow = np.clip(1 - (edge - 0.03) / 0.13, 0, 1)
    fold = np.sin(edge * 7 + 3 * noise(33, 6, 1.3)) * np.clip(1 - edge / 3, 0, 1)
    height = 0.25 * step(edge, 0.1, 0.7) + 0.08 * fold + 0.09 * noise(34, 1.6, 0.7)
    # The crust must never look warm, so its light and dark stay close to the dark colour.
    crust = lit(np.full((SIZE, SIZE), 0.03), height, 0.022)
    return np.maximum(glow, np.minimum(crust, 0.05))


def fungus() -> np.ndarray:
    """Round caps of many sizes in loose clumps, each with a dark ring, gills and a shadow, on a matted floor."""
    random = np.random.default_rng(41)
    at = (np.stack(np.meshgrid(np.arange(SIZE), np.arange(SIZE)), -1) + 0.5) * METRES / SIZE
    clumps = random.uniform(0, METRES, (26, 2))
    centres = np.repeat(clumps, 7, axis=0) + random.normal(0, 3, (26 * 7, 2))
    threads = 1 - step(np.abs(noise(42, 5, 0.9)), 0.0, 0.05)
    sheet = 0.15 + 0.12 * threads + 0.06 * noise(43, 1.2, 0.4)
    height = 0.05 * threads + 0.08 * noise(44, 2, 0.8)
    for centre, radius in zip(centres, random.uniform(0.5, 2, len(centres)), strict=True):
        # The shortest way round, so that caps wrap over the sides.
        apart = (at - centre + METRES / 2) % METRES - METRES / 2
        turn = np.arctan2(apart[..., 1], apart[..., 0])
        away = np.linalg.norm(apart, axis=2) / radius * (1 + 0.02 * np.sin(turn * 3 + radius * 9) + 0.015 * np.sin(turn * 7))
        gills = 0.88 + 0.12 * np.sin(turn * round(16 * radius))
        cap = np.where((away > 0.45) & (away < 0.65), 0.45, np.where(away > 0.65, gills, 1))
        cap = cap * np.where(away > 0.9, 0.3, 1)
        dome = height.mean() + 0.25 + 0.42 * radius * np.sqrt(np.clip(1 - away**2, 0, 1))
        sheet = np.where(away < 1, cap, sheet)
        height = np.where(away < 1, dome, height)
    spots = stones(2600, 45, 0.05, 0.2)
    return lit(np.clip(sheet + 0.5 * spots, 0, 1.1), height + 0.3 * spots, 0.33, 0.9)


def ice() -> np.ndarray:
    """A smooth sheet with long, pale cracks that cross each other, finer ones below, and patches of frost."""
    lines = np.zeros((SIZE, SIZE))
    across, down = np.meshgrid(np.arange(SIZE) / SIZE, np.arange(SIZE) / SIZE)
    bend = waves([(1, 2, 0.05, 0.1), (3, -2, 0.03, 0.5)]) + 0.012 * noise(61, 8, 1.1)
    for x, y, start in [(1, 2, 0.1), (1, 2, 0.45), (-3, 1, 0.3), (-3, 1, 0.8), (2, -1, 0.6)]:
        # Metres from the nearest crack in this direction.
        away = np.abs((x * across + y * down + start + bend + 0.5) % 1 - 0.5) * METRES / np.hypot(x, y)
        # A sharp line, and the broken ice beside it.
        beside = 0.4 * np.clip(1 - away / 1.3, 0, 1) * step(noise(62, 2, 0.8), -0.3, 0.7)
        lines = np.maximum(lines, np.maximum(np.clip(1 - away / 0.22, 0, 1), beside))
    fine = 1 - step(np.abs(noise(63, 9, 1.0)), 0.0, 0.03)
    frost = step(noise(64, 11, 1.1), 0.15, 0.6)
    drift = np.sin(2 * np.pi * (down * 60 + across * 20 + 0.9 * noise(65, 7, 1.3))) * frost
    shade = 0.12 + 0.75 * lines + 0.2 * fine + frost * (0.16 + 0.08 * noise(66, 0.8, 0.2)) + 0.05 * noise(67, 14, 1.6)
    height = -0.1 * lines + 0.03 * drift + 0.05 * frost + 0.02 * noise(68, 1.5, 0.7)
    return lit(np.clip(shade, 0, 1), height, 0.128)


def ruin() -> np.ndarray:
    """Square floor plates with bolts and broken corners. Some are missing. A wall runs around every fourth."""
    metres = np.arange(SIZE) * METRES / SIZE
    across, down = np.meshgrid(metres, metres)
    random = np.random.default_rng(51)
    plate = random.choice([0.3, 0.75, 0.85, 1.0], (16, 16), p=[0.15, 0.3, 0.3, 0.25])
    row, column = (down // 4).astype(int), (across // 4).astype(int)
    shade = plate[row, column]
    missing = shade < 0.5
    rough = noise(52, 3, 0.9)
    side = np.minimum(across % 4, 4 - across % 4)
    end = np.minimum(down % 4, 4 - down % 4)
    seam = np.minimum(side, end)
    # A corner of some plates has broken off.
    broken = random.uniform(-0.5, 1.5, (16, 16))[row, column]
    whole = step(np.hypot(side, end) + 0.5 * rough - broken, 0, 0.08) * ~missing
    bolt = step(0.17 - np.hypot(side - 0.45, end - 0.45), 0, 0.06) * whole
    # Each plate has a raised pattern of its own: ribs one way, ribs the other way, or a flat panel.
    kind = random.integers(0, 3, (16, 16))[row, column]
    inner = step(seam, 0.75, 0.85)
    ribs = np.where(kind == 0, across, down) % 0.5 / 0.5
    raised = np.where(kind == 2, inner, inner * step(np.abs(ribs - 0.5), 0.12, 0.2)) * whole
    wall = np.minimum(np.minimum(across % 16, 16 - across % 16), np.minimum(down % 16, 16 - down % 16))
    scratch = 1 - step(np.abs(noise(53, 7, 0.8, (1, 7))), 0.0, 0.03)
    worn = step(noise(54, 6, 0.9), 0.1, 0.7)
    rubble = stones(3200, 55, 0.06, 0.4, np.where(whole > 0.5, 0.05, 0.9))
    height = 0.16 * whole * step(seam, 0.04, 0.16) + 0.05 * raised + 0.06 * bolt + rubble
    height = height + 0.05 * rough * (1 - 0.7 * whole)
    shade = np.where(whole > 0.5, shade, 0.28) * (1 - 0.25 * worn) + 0.12 * scratch * whole + 0.05 * noise(56, 1, 0.2)
    shade = shade * step(seam, 0.03, 0.14) * step(wall, 0.5, 0.62)
    return lit(np.clip(shade + 0.25 * (rubble > 0.02), 0, 1.2), height, 0.430)


def main() -> None:
    sheet = np.vstack([dust(), rock(), old_slag(), glass(), molten_slag(), fungus(), ice(), ruin()])
    TARGET.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray((sheet * 255).round().astype("u1")).save(TARGET, optimize=True)
    print(f"{TARGET.name}: {TARGET.stat().st_size / 1000:.0f} kB")


if __name__ == "__main__":
    main()
