#!/usr/bin/env python3
"""Repaint asset pack models in the Slagfall palette.

Run: python3 art-source/repaint.py <folder holding the unpacked packs>

The folder needs one folder for each pack: kenney, kaykit and quaternius.
Each file in art-source/repaint/ lists the models for the folder of the same name
in game/art/. For each model, every face takes the palette colour paired with the
listed colour nearest to its original. Faces that point up can take the "top"
colour instead. Colours listed under "glow" also give off light. "join" turns
a model made of several parts into one, drawn in one call and standing at the
origin. Its parts can no longer move on their own.

Every model uses one material and two tiny shared textures, palette.png for paint
and palette_glow.png for light. This script draws both from palette.gd. Run it
again after any change there, because models find a colour by its place.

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
# How many colours fit in the texture. Add new ones at the end of palette.gd, in a free place, so
# that finished models keep pointing at the right colours.
PLACES = 32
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


def placed(gltf: dict) -> list[tuple[dict, np.ndarray]]:
    """Every mesh in the scene, with the matrix that puts it in its place."""
    found = []

    def visit(index: int, parent: np.ndarray) -> None:
        node = gltf["nodes"][index]
        if "matrix" in node:
            raise ValueError("Nodes placed by a matrix are not supported")
        x, y, z, w = node.get("rotation", [0, 0, 0, 1])
        turn = np.array(
            [
                [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
            ]
        )
        local = np.eye(4)
        local[:3, :3] = turn * node.get("scale", [1, 1, 1])
        local[:3, 3] = node.get("translation", [0, 0, 0])
        here = parent @ local
        if "mesh" in node:
            found.append((gltf["meshes"][node["mesh"]], here))
        for child in node.get("children", []):
            visit(child, here)

    for root in gltf["scenes"][gltf.get("scene", 0)]["nodes"]:
        visit(root, np.eye(4))
    return found


def join(parts: list[dict[str, np.ndarray]], places: list[np.ndarray]) -> dict[str, np.ndarray]:
    """One set of corners from many, centred and standing on the ground."""
    for part, place in zip(parts, places, strict=True):
        part["POSITION"] = part["POSITION"] @ place[:3, :3].T + place[:3, 3]
        normals = part["NORMAL"] @ np.linalg.inv(place[:3, :3])
        part["NORMAL"] = normals / np.linalg.norm(normals, axis=1, keepdims=True)
    whole = {name: np.concatenate([part[name] for part in parts]).astype("<f4") for name in parts[0]}
    low, high = whole["POSITION"].min(0), whole["POSITION"].max(0)
    whole["POSITION"] -= np.array([(low[0] + high[0]) / 2, low[1], (low[2] + high[2]) / 2], "<f4")
    return whole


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

    def add_part(self, part: dict[str, np.ndarray]) -> dict:
        """One primitive from the corners of its faces, three for each face."""
        # Merge corners that match in every way.
        packed = np.hstack([values.astype("<f8") for values in part.values()])
        _, first, joined = np.unique(packed, axis=0, return_index=True, return_inverse=True)
        attributes = {
            name: self.add(np.ascontiguousarray(values[first]), 34962, name == "POSITION")
            for name, values in part.items()
        }
        kind = "<u2" if len(first) < 65535 else "<u4"
        indices = self.add(joined.reshape(-1, 1).astype(kind), 34963)
        return {"attributes": attributes, "indices": indices, "material": 0}

    def pack(self, scene: dict) -> bytes:
        """The finished .glb file, with the one material that every model shares."""
        result = {"asset": {"version": "2.0", "generator": "Slagfall repaint.py"}} | scene
        result |= {
            "materials": [
                {
                    "name": "palette",
                    "pbrMetallicRoughness": {
                        "baseColorTexture": {"index": 0},
                        "metallicFactor": 0,
                        "roughnessFactor": 0.8,
                    },
                    "emissiveTexture": {"index": 1},
                    "emissiveFactor": [1, 1, 1],
                }
            ],
            "textures": [{"source": 0, "sampler": 0}, {"source": 1, "sampler": 0}],
            "images": [{"uri": "../palette.png"}, {"uri": "../palette_glow.png"}],
            # Read one exact pixel, and never blend neighbouring colours.
            "samplers": [{"magFilter": 9728, "minFilter": 9728}],
            "accessors": self.accessors,
            "bufferViews": self.views,
            "buffers": [{"byteLength": len(self.data)}],
        }
        text = json.dumps(result, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        body = bytes(self.data) + bytes(-len(self.data) % 4)
        chunks = struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(body), 0x004E4942) + body
        return struct.pack("<4sII", b"glTF", 2, 12 + len(chunks)) + chunks


def read_palette() -> dict[str, np.ndarray]:
    source = (ART / "palette.gd").read_text(encoding="utf-8")
    return {name: rgb(colour) for name, colour in re.findall(r'const (\w+) := Color\("(#\w{6})"\)', source)}


def texture_rows(palette: dict[str, np.ndarray]) -> np.ndarray:
    """The colours as bytes, with black in the places that are still free."""
    if len(palette) > PLACES:
        raise ValueError("The palette is full. More places would mean making every model again")
    colours = np.zeros((PLACES, 3), "u1")
    colours[: len(palette)] = np.array([colour * 255 for colour in palette.values()]).round()
    return colours


def places_in(palette: dict[str, np.ndarray], names: list[str] | np.ndarray, glow: list[str]) -> np.ndarray:
    """Where each colour is in the palette texture. Glowing colours use the lower row."""
    order = {name: (place + 0.5) / PLACES for place, name in enumerate(palette)}
    return np.array([[order[name], 0.75 if name in glow else 0.25] for name in names], "<f4")


def original_colours(gltf: dict, primitive: dict, uv: np.ndarray, texture: Path) -> np.ndarray:
    """The original colour in the middle of each face."""
    paint = gltf["materials"][primitive["material"]]["pbrMetallicRoughness"]
    if "baseColorTexture" not in paint:
        return np.tile(srgb(np.array(paint["baseColorFactor"][:3])), (len(uv), 1))
    image = np.asarray(Image.open(texture).convert("RGB")) / 255
    middle = uv.mean(1) % 1
    height, width = image.shape[:2]
    return image[(middle[:, 1] * height).astype(int), (middle[:, 0] * width).astype(int)]


def repaint(packs: Path, recipe: dict, palette: dict[str, np.ndarray]) -> bytes:
    path = packs / recipe["source"]
    gltf, data = load(path)
    out = Writer()
    sources = np.array([rgb(colour) for colour in recipe["colours"]])
    targets = np.array(list(recipe["colours"].values()), dtype=object)
    glow = recipe.get("glow", [])
    joining = recipe.get("join", False)
    if joining and gltf.get("skins"):
        raise ValueError("An animated model cannot be joined")
    parts, places_of_parts = [], []
    for mesh, place in placed(gltf) if joining else [(mesh, None) for mesh in gltf["meshes"]]:
        primitives = []
        for primitive in mesh["primitives"]:
            faces = read(gltf, data, primitive["indices"]).reshape(-1, 3).astype(int)
            corners = {name: read(gltf, data, i)[faces] for name, i in primitive["attributes"].items()}
            uv = corners.pop("TEXCOORD_0")
            texture = packs / recipe["texture"] if "texture" in recipe else None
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

            corners["TEXCOORD_0"] = np.repeat(places_in(palette, names, glow)[:, None], 3, axis=1)
            part = {name: values.reshape(-1, values.shape[2]) for name, values in corners.items()}
            if joining:
                # The place is in the pack's own size, so scale its offset too.
                scaled = place.copy()
                scaled[:3, 3] *= recipe.get("scale", 1)
                parts.append(part)
                places_of_parts.append(scaled)
            else:
                primitives.append(out.add_part(part))
        if not joining:
            mesh["primitives"] = primitives
    if joining:
        name = Path(recipe["source"]).stem
        gltf |= {
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [{"name": name, "mesh": 0}],
            "meshes": [{"name": name, "primitives": [out.add_part(join(parts, places_of_parts))]}],
        }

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
    return out.pack({key: gltf[key] for key in kept if gltf.get(key) not in (None, [])})


def main(packs: Path) -> None:
    palette = read_palette()
    colours = texture_rows(palette)
    black = np.zeros_like(colours)
    # A glowing face reads the lower row: black paint, and its colour as light.
    for file, rows in {"palette.png": [colours, black], "palette_glow.png": [black, colours]}.items():
        Image.fromarray(np.array(rows).repeat(4, axis=0).repeat(4, axis=1)).save(ART / file)
    for listed in sorted((HERE / "repaint").glob("*.json")):
        folder = ART / listed.stem
        folder.mkdir(parents=True, exist_ok=True)
        for name, recipe in json.loads(listed.read_text(encoding="utf-8")).items():
            size = (folder / name).write_bytes(repaint(packs, recipe, palette))
            print(f"{listed.stem}/{name}: {size / 1000:.0f} kB")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(Path(sys.argv[1]))
