#!/usr/bin/env python3
"""Build the game's own models with Blender.

Run: python3 art-source/models/build.py [names...] [--blend file.blend]

Needs Blender as a Python module, numpy and Pillow: pip install bpy==5.3.1 numpy pillow
It takes about 1 GB, so use a virtual environment outside this repository.

Without names it builds everything. The same script always writes the same files. With
--blend it also saves the models side by side in a Blender file, to look at or to try a
change in. The game reads only the .glb files, so bring a change back into the script.
"""

import argparse

import bpy

import buildings
import colony
import crews
import defences
import deposits
import fighters
import hive
import machines
import outpost
import shields
import slag
import supply
import vehicles

GROUPS = [buildings, colony, crews, defences, deposits, fighters, hive, machines, outpost, shields, slag, supply, vehicles]


def main() -> None:
    options = argparse.ArgumentParser()
    options.add_argument("names", nargs="*")
    options.add_argument("--blend")
    chosen = options.parse_args()
    makers = {maker.__name__: maker for group in GROUPS for maker in group.MODELS}
    if unknown := set(chosen.names) - set(makers):
        options.error(f"no model called {', '.join(sorted(unknown))}")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    for name in chosen.names or makers:
        model = makers[name]()
        model.save()
        if chosen.blend:
            model.to_scene()
    if chosen.blend:
        place = 0.0
        for thing in bpy.context.scene.collection.objects:
            place += thing.dimensions.x / 2
            thing.location.x = place
            place += thing.dimensions.x / 2 + 2
        bpy.ops.wm.save_as_mainfile(filepath=chosen.blend)


if __name__ == "__main__":
    main()
