#!/usr/bin/env python3
"""Repaint asset pack models in the Slagfall palette.

Run: python3 art-source/repaint.py <folder holding the unpacked packs>

The folder needs one folder for each pack: kenney, kaykit and quaternius.
repaint.json lists the models. For each one, every face takes the palette colour
paired with the listed colour nearest to its original. Faces that point up can
take the "top" colour instead. Colours listed under "glow" also give off light.

Every model uses one small shared texture, game/art/palette.png, which this
script draws from palette.gd. Run it again after changing a colour. Do not add or
reorder colours without running it, because models find a colour by its place.

Needs numpy and Pillow.
"""

import json
import re
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
ART = HERE.parent / "game" / "art"
TYPES = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
CODES = {np.dtype(name): code for code, name in TYPES.items()}
SIZES = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
NAMES = {size: name for name, size in SIZES.items()}


def rgb(text: str) -> np.ndarray:
    return np.array([int(text[i : i + 2], 16) for i in (1, 3, 5)]) / 255


def srgb(colour: np.ndarray) -> np.ndarray:
    return np.where(colour <= 0.0031308, colour * 12.92, 1.055 * colour ** (1 / 2.4) - 0.055)


def load(path: Path) -> tuple[dict, bytes]:
    raw = path.read_bytes()
    if raw[:4] != b"glTF":
        gltf = json.loads(raw)
        return gltf, (path.parent / gltf["buffers"][0]["uri"]).read_bytes()
    length = struct.unpack_from("<I", raw, 12)[0]
    return json.loads(raw[20 : 20 + length]), raw[28 + length :]


def read(gltf: dict, data: bytes, index: int) -> np.ndarray:
    accessor = gltf["accessors"][index]
    view = gltf["bufferViews"][accessor["bufferView"]]
    kind, size = np.dtype(TYPES[accessor["componentType"]]), SIZES[accessor["type"]]
    if view.get("byteStride", kind.itemsize * size) != kind.itemsize * size:
        raise ValueError("Interleaved data is not supported")
    start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    return np.frombuffer(data, kind, accessor["count"] * size, start).reshape(-1, size)


class Writer:
    """Collects arrays into one glTF buffer."""

    def __init__(self) -> None:
        self.data, self.views, self.accessors = bytearray(), [], []

    def add(self, values: np.ndarray, target: int | None = None, bounds: bool = False) -> int:
        self.data += bytes(-len(self.data) % 4)
        view = {"buffer": 0, "byteOffset": len(self.data), "byteLength": values.nbytes}
        self.views.append(view | ({"target": target} if target else {}))
        self.data += values.tobytes()
        accessor = {
            "bufferView": len(self.views) - 1,
            "componentType": CODES[values.dtype],
            "count": len(values),
            "type": NAMES[values.shape[1]],
        }
        if bounds:
            accessor |= {"min": values.min(0).tolist(), "max": values.max(0).tolist()}
        self.accessors.append(accessor)
        return len(self.accessors) - 1


def original_colours(gltf: dict, primitive: dict, uv: np.ndarray, texture: Path) -> np.ndarray:
    """The original colour in the middle of each face."""
    paint = gltf["materials"][primitive["material"]]["pbrMetallicRoughness"]
    if "baseColorTexture" not in paint:
        return np.tile(srgb(np.array(paint["baseColorFactor"][:3])), (len(uv), 1))
    image = np.asarray(Image.open(texture).convert("RGB")) / 255
    middle = uv.mean(1) % 1
    height, width = image.shape[:2]
    return image[(middle[:, 1] * height).astype(int), (middle[:, 0] * width).astype(int)]


def repaint(pack: Path, recipe: dict, palette: dict[str, np.ndarray]) -> bytes:
    path = pack / recipe["source"]
    gltf, data = load(path)
    out = Writer()
    sources = np.array([rgb(colour) for colour in recipe["colours"]])
    targets = np.array(list(recipe["colours"].values()), dtype=object)
    glow = recipe.get("glow", [])
    order = {name: (place + 0.5) / len(palette) for place, name in enumerate(palette)}
    surface = {"metallicFactor": 0, "roughnessFactor": 0.8}
    # Glowing faces show their exact colour in any light.
    dark = {"baseColorFactor": [0, 0, 0, 1], **surface}
    materials = [
        {"name": "paint", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, **surface}},
        {"name": "glow", "pbrMetallicRoughness": dark, "emissiveTexture": {"index": 0}, "emissiveFactor": [1, 1, 1]},
    ]

    for mesh in gltf["meshes"]:
        primitives = []
        for primitive in mesh["primitives"]:
            faces = read(gltf, data, primitive["indices"]).reshape(-1, 3).astype(int)
            corners = {name: read(gltf, data, i)[faces] for name, i in primitive["attributes"].items()}
            uv = corners.pop("TEXCOORD_0")
            texture = pack / recipe["texture"] if "texture" in recipe else None
            if texture is None and gltf.get("images"):
                texture = path.parent / gltf["images"][0]["uri"]
            before = original_colours(gltf, primitive, uv, texture)
            names = targets[np.linalg.norm(before[:, None] - sources, axis=2).argmin(1)]
            if "top" in recipe:
                names[corners["NORMAL"].mean(1)[:, 1] > 0.5] = recipe["top"]
            if recipe.get("scale"):
                if gltf.get("skins"):
                    raise ValueError("Scale an animated model in the game, not here")
                corners["POSITION"] = (corners["POSITION"] * recipe["scale"]).astype("<f4")

            places = np.array([[order[name], 0.5] for name in names], "<f4")
            corners["TEXCOORD_0"] = np.repeat(places[:, None], 3, axis=1)
            glowing = np.isin(names, glow)
            for material, chosen in enumerate([~glowing, glowing]):
                if not chosen.any():
                    continue
                part = {name: values[chosen].reshape(-1, values.shape[2]) for name, values in corners.items()}
                # Merge corners that match in every way.
                packed = np.hstack([values.astype("<f8") for values in part.values()])
                _, first, joined = np.unique(packed, axis=0, return_index=True, return_inverse=True)
                attributes = {
                    name: out.add(np.ascontiguousarray(values[first]), 34962, name == "POSITION")
                    for name, values in part.items()
                }
                kind = "<u2" if len(first) < 65535 else "<u4"
                indices = out.add(joined.reshape(-1, 1).astype(kind), 34963)
                primitives.append({"attributes": attributes, "indices": indices, "material": material})
        mesh["primitives"] = primitives

    moved: dict[int, int] = {}

    def move(index: int, bounds: bool = False) -> int:
        if index not in moved:
            moved[index] = out.add(read(gltf, data, index), bounds=bounds)
        return moved[index]

    for skin in gltf.get("skins", []):
        skin["inverseBindMatrices"] = move(skin["inverseBindMatrices"])
    for animation in gltf.get("animations", []):
        for sampler in animation["samplers"]:
            sampler["input"] = move(sampler["input"], bounds=True)
            sampler["output"] = move(sampler["output"])
    if not gltf.get("skins"):
        # Some packs lay their models out side by side. Put this one at the origin.
        for node in gltf["nodes"]:
            node.pop("translation", None)

    kept = ("scene", "scenes", "nodes", "meshes", "skins", "animations")
    result = {"asset": {"version": "2.0", "generator": "Slagfall repaint.py"}}
    result |= {key: gltf[key] for key in kept if gltf.get(key) not in (None, [])}
    result |= {
        "materials": materials,
        "textures": [{"source": 0, "sampler": 0}],
        "images": [{"uri": "../palette.png"}],
        # Read one exact pixel, and never blend neighbouring colours.
        "samplers": [{"magFilter": 9728, "minFilter": 9728}],
        "accessors": out.accessors,
        "bufferViews": out.views,
        "buffers": [{"byteLength": len(out.data)}],
    }
    text = json.dumps(result, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    body = bytes(out.data) + bytes(-len(out.data) % 4)
    chunks = struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(body), 0x004E4942) + body
    return struct.pack("<4sII", b"glTF", 2, 12 + len(chunks)) + chunks


def main(packs: Path) -> None:
    source = (ART / "palette.gd").read_text(encoding="utf-8")
    palette = {name: rgb(colour) for name, colour in re.findall(r'const (\w+) := Color\("(#\w{6})"\)', source)}
    swatches = np.array([[colour * 255 for colour in palette.values()]]).round().astype("u1")
    Image.fromarray(swatches.repeat(4, axis=0).repeat(4, axis=1)).save(ART / "palette.png")
    recipes = json.loads((HERE / "repaint.json").read_text(encoding="utf-8"))
    for name, recipe in recipes.items():
        target = ART / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(repaint(packs / target.parent.name, recipe, palette))
        print(f"{name}: {target.stat().st_size / 1000:.0f} kB")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(Path(sys.argv[1]))
