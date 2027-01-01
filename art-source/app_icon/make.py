"""Make every size of the app icon from moon.png.

Run: pip install pillow numpy shapely, then python3 art-source/app_icon/make.py [folder for store pictures]
The game's files go to game/art/app_icon. With a folder, the pictures that the
stores ask for go there: Google Play 512, Apple 1024.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

import one_colour as one_colour_icons

HERE = Path(__file__).parent
GAME = HERE.parents[1] / "game/art/app_icon"
SKY = [(0, "#1a1422"), (0.65, "#6a2838"), (1, "#b8452f")]  # top to bottom
BIG = 1024


def rgb(colour):
    return np.array([int(colour[i : i + 2], 16) for i in (1, 3, 5)], float)


def sky(size):
    at = np.linspace(0, 1, size)
    stops = [s[0] for s in SKY]
    bands = np.stack([np.interp(at, stops, [rgb(s[1])[c] for s in SKY]) for c in range(3)], 1)
    return Image.fromarray(np.repeat(bands[:, None].round().astype("u1"), size, 1)).convert("RGBA")


def lit(moon):
    """The moon with the light of its molten parts around it, still on a clear background."""
    a = np.asarray(moon).astype(float) / 255
    cover = a[..., 3:]
    drawn = a[..., :3] * cover
    hot = np.clip((drawn.max(-1, keepdims=True) - 0.7) / 0.3, 0, 1) * drawn
    source = Image.fromarray((hot * 255).astype("u1"))
    light = sum(
        np.asarray(source.filter(ImageFilter.GaussianBlur(BIG * r))).astype(float) / 255 * k
        for r, k in ((0.006, 0.35), (0.025, 0.4), (0.08, 0.45))
    ) * np.array([1, 0.8, 0.6])
    light = np.clip(light, 0, 1)
    cover = cover + (1 - cover) * light.max(-1, keepdims=True)
    colour = (1 - (1 - drawn) * (1 - light)) / np.clip(cover, 1e-4, 1)
    return Image.fromarray((np.concatenate([np.clip(colour, 0, 1), cover], -1) * 255).round().astype("u1"))


def shape(size, inset, radius):
    """A square with round corners, as a mask with smooth edges."""
    k = 4
    mask = Image.new("L", (size * k, size * k))
    box = [inset * k, inset * k, (size - inset) * k - 1, (size - inset) * k - 1]
    ImageDraw.Draw(mask).rounded_rectangle(box, radius * k, fill=255)
    return mask.resize((size, size), Image.LANCZOS)


def one_colour(size, scale):
    """The shape Android tints to match the phone's theme."""
    k = size * 4 / 108 * scale
    move = size * 2 * (1 - scale)
    alpha = np.zeros((size * 4, size * 4))
    for shape_, strength in one_colour_icons.ICONS["moon"]():
        mask = Image.new("L", (size * 4, size * 4))
        for p in getattr(shape_, "geoms", [shape_]):
            if p.geom_type == "Polygon":
                layer = Image.new("L", mask.size)
                e = ImageDraw.Draw(layer)
                e.polygon([(x * k + move, y * k + move) for x, y in p.exterior.coords], fill=255)
                for hole in p.interiors:
                    e.polygon([(x * k + move, y * k + move) for x, y in hole.coords], fill=0)
                mask = Image.fromarray(np.maximum(np.asarray(mask), np.asarray(layer)))
        alpha = np.maximum(alpha, np.asarray(mask) * strength)
    out = Image.new("RGBA", (size, size), (255, 255, 255, 0))
    out.putalpha(Image.fromarray(alpha.round().astype("u1")).resize((size, size), Image.LANCZOS))
    return out


def main():
    moon = Image.open(HERE / "moon.png").convert("RGBA")
    front = lit(moon)
    full = Image.alpha_composite(sky(BIG), front)
    small = lambda im, size: im.resize((size, size), Image.LANCZOS)
    save = lambda im, path: im.save(path, optimize=True)

    # Linux, Windows and the game's own window.
    tile = full.copy()
    tile.putalpha(shape(BIG, 16, 200))
    save(small(tile, 256), GAME / "icon.png")
    # Mac: a smaller tile with room around it, as Apple's own icons have.
    mac = Image.new("RGBA", (BIG, BIG))
    mac.paste(small(full, 824), (100, 100))
    mac.putalpha(shape(BIG, 100, 185))
    save(mac, GAME / "export/mac_1024.png")
    # Android: the phone cuts its own shape, and only the middle 66 of 108 is always visible.
    layer = Image.new("RGBA", (432, 432))
    part = small(front, 250)
    layer.paste(part, (91, 91))
    save(layer, GAME / "export/android_front_432.png")
    save(sky(432).convert("RGB"), GAME / "export/android_back_432.png")
    save(one_colour(432, 250 / 432), GAME / "export/android_one_colour_432.png")
    save(small(tile, 192), GAME / "export/android_old_192.png")
    if len(sys.argv) > 1:
        folder = Path(sys.argv[1])
        folder.mkdir(parents=True, exist_ok=True)
        save(small(full, 512), folder / "google-play-512.png")
        save(full.convert("RGB"), folder / "apple-1024.png")


main()
