"""The leftover machines and the sites they work from. Hostile, so always sharp and angular.

A site or a machine comes in three states, all from one function. "working" has the machines'
own lights. "turned" now works for the player: the same outline with our lamps, a pale painted
band and our sign on a mast. "dark" has no lights, and is what the broken versions are cut from.
"""

import math

from mathutils import Matrix

from buildings import hoop
from kit import FOOTING, Model, Point

LIGHTS = {"working": "MACHINE", "turned": "LAMP", "dark": "ASH_DARK"}


def begin(name: str, folder: str, most_triangles: int, state: str) -> tuple[Model, str]:
    """An empty model and the colour of its lights. Only a working one may use MACHINE."""
    ending = "_turned" if state == "turned" else ""
    return Model(name + ending, folder, most_triangles, ("MACHINE",) if state == "working" else (), sharp=True), LIGHTS[state]


def floor(m: Model, outline: list[tuple[float, float]]) -> None:
    """The ground plate of a site: almost black and pointed, where our buildings have a grey one with cut corners."""
    m.slab(outline, 0.3 + FOOTING, (0, 0, -FOOTING), "ASH_DARK", along="z")


def both(outline: list[tuple[float, float]]) -> list[tuple[float, float]]:
    """Adds the mirror image of the right half of an outline."""
    return outline + [(-x, y) for x, y in reversed(outline) if x]


def own_paint(state: str) -> str:
    """The colour on a machine that nobody paints: old rust, until it works for the player."""
    return "PAINT" if state == "turned" else "OLD_RUST"


def our_sign(m: Model, at: Point, size: float = 1) -> None:
    """The company's board on a mast. It leans back, so that it shows from above."""
    x, y, z = at
    m.box((0.3 * size, 0.3 * size, 1.85 * size), at, "HULL")
    for wide, low, high, near, colour in ((2.6, 0, 1.9, 0, "HULL"), (2.1, 0.25, 1.65, 0.12, "PAINT")):
        # Both boards lean by the same slope, and the painted one lies on the pale one.
        rows = [(low * 0.8 - near, low), (high * 0.8 - near, high), (high * 0.8 + 0.2, high), (low * 0.8 + 0.2, low)]
        m.slab([(a * size, b * size) for a, b in rows], wide * size, (x, y - 0.5 * size, z + 1.7 * size), colour)


def depot(state: str = "working") -> Model:
    """Sends out haulers. Signature: one long wedge roof with three open bays, and three ramps like the teeth of a fork."""
    m, light = begin("depot", "sites", 2500, state)
    floor(m, both([(5.6, -2.4), (5.6, 4.2), (4.4, 5.6)]))
    # The ramps stand alone in front, so that the ground shows between them.
    for x in (-3.6, 0, 3.6):
        m.slab([(-2.2, 0.7), (-5.8, 0.05), (-5.8, -FOOTING), (-2.2, -FOOTING)], 2.3, (x, 0, 0), "ASH_DARK")
        m.slab([(-2.3, 0.78), (-5.5, 0.2), (-5.5, 0.1), (-2.3, 0.6)], 0.4, (x, 0, 0), light)
        # The dark inside of the bay.
        m.box((2.7, 0.3, 3.3), (x, -0.9, 0.3), "ASH_DARK")
    m.slab([(-0.8, 0.3), (-0.8, 4.0), (4.8, 1.6), (4.8, 0.3)], 10.4, (0, 0, 0), "HULL_DARK")
    # Sharp walls between the bays.
    for x in (-5.4, -1.8, 1.8, 5.4):
        m.slab([(-3.6, 0.3), (-2.3, 4.3), (0.5, 4.0), (0.5, 0.3)], 0.6, (x, 0, 0), own_paint(state))
    # The roof: high at the front, falling to a sharp edge at the back.
    m.slab([(-2.7, 4.6), (-2.3, 5.4), (5.7, 1.7), (5.7, 1.3), (-2.3, 4.1)], 11.7, (0, 0, 0), "HULL_DARK")
    m.slab([(-2.8, 4.85), (-2.46, 5.52), (-2.0, 5.4), (-2.3, 4.7)], 11.4, (0, 0, 0), light)
    for x in (-5.5, -1.8, 1.8, 5.5):
        m.slab([(-1.8, 5.1), (-1.4, 5.7), (5.75, 1.95), (5.75, 1.5)], 0.5, (x, 0, 0), "ASH_DARK")
    if state == "turned":
        m.slab([(0.6, 4.0), (0.6, 4.2), (2.6, 3.28), (2.6, 3.0)], 11.2, (0, 0, 0), "HULL")
        our_sign(m, (3.6, 3.6, 2.4))
    return m


def depot_turned() -> Model:
    """The depot, now the player's."""
    return depot("turned")


def depot_broken() -> Model:
    """The depot with one end of its roof sheared off."""
    m = depot("dark")
    m.name = "depot_broken"
    m.break_off((1.0, 0, 2.6), (0.75, 0.1, 1))
    m.rubble([(4.2, -3.6, 1.6), (0.4, -4.4, 1.2), (3.2, 3.2, 1.5)], "HULL_DARK", z=0.1)
    m.slab([(-0.5, 0), (0.3, 1.0), (0.6, 0)], 4.2, (3.2, -1.7, 0.3), "OLD_RUST", turn=24)
    return m


def guard_post(state: str = "working") -> Model:
    """Sends out sentries. Signature: a tall, narrow blade of a tower on a small star of spikes."""
    m, light = begin("guard_post", "sites", 2500, state)
    star = [(math.cos(a * math.pi / 4), math.sin(a * math.pi / 4)) for a in range(8)]
    floor(m, [(x * r, y * r) for (x, y), r in zip(star, (2.1, 4.8) * 4, strict=True)])
    # Four fins hold the tower up.
    for turn in (45, 135, 225, 315):
        m.slab([(0.6, 0.3), (4.3, 0.3), (0.6, 2.4)], 0.5, (0, 0, 0), own_paint(state), along="y", turn=turn)
    m.box((2.2, 3.0, 5.6), (0, 0.2, 0.3), "ASH_DARK", narrow=(0.65, 0.6), shift=(0, 0.2))
    # The head: an arrow that points forward, with one eye across its edge.
    m.slab([(0, -2.6), (1.7, 0.2), (0.9, 2.2), (-0.9, 2.2), (-1.7, 0.2)], 0.9, (0, 0, 5.4), "HULL_DARK", along="z")
    m.slab([(0, -2.85), (1.95, 0.2), (1.5, 0.2), (0, -2.2), (-1.5, 0.2), (-1.95, 0.2)], 0.4, (0, 0, 5.75), light, along="z")
    # The blade on top.
    m.slab([(-1.8, 6.3), (2.1, 6.3), (2.7, 8.0), (1.7, 8.0)], 0.7, (0, 0, 0), own_paint(state))
    # A lit slit down the front of the tower.
    m.slab([(-1.42, 0.6), (-0.68, 4.9), (-0.4, 4.9), (-1.1, 0.6)], 0.35, (0, 0, 0), light)
    if state == "turned":
        m.box((2.3, 3.1, 1.2), (0, 0.27, 2.5), "HULL", narrow=(0.9, 0.9))
        our_sign(m, (2.9, 0.4, 0.2))
    return m


def guard_post_turned() -> Model:
    """The guard post, now the player's."""
    return guard_post("turned")


def guard_post_broken() -> Model:
    """The tower has snapped, and its head lies in front of it."""
    m = guard_post("dark")
    m.name = "guard_post_broken"
    m.break_off((0, 0, 2.7), (0.5, -0.3, 1))
    m.slab([(0, -2.4), (1.6, 0.2), (0.9, 2.0), (-0.9, 2.0), (-1.6, 0.2)], 0.9, (2.9, -2.2, 0), "HULL_DARK", along="z", turn=50)
    m.rubble([(-2.3, -2.0, 1.2), (0.3, -2.9, 1.0)], "OLD_RUST")
    return m


def repair_bay(state: str = "working") -> Model:
    """Mends machines. Signature: a crane that arches over an open floor, with a claw hanging from it."""
    m, light = begin("repair_bay", "sites", 2500, state)
    floor(m, both([(2.2, -3.6), (3.6, -5.8), (5.8, -4.4), (5.8, 4.6), (4.2, 5.6)]))
    # The arch.
    m.slab(both([(5.8, 0.3), (5.0, 4.6), (1.8, 7.3)]) + both([(4.2, 0.3), (3.7, 4.0), (1.3, 5.9)])[::-1],
           1.3, (0, 2.2, 0), "HULL_DARK", along="y")
    m.slab(both([(5.0, 4.72), (1.8, 7.5)]) + both([(4.8, 4.5), (1.7, 7.2)])[::-1], 0.5, (0, 2.2, 0), light, along="y")
    for x in (-5, 5):
        m.slab([(-3.2, 0.3), (0.9, 0.3), (0.9, 3.6)], 0.7, (x, 1.0, 0), own_paint(state))
    # The claw. In a broken bay it has fallen, or pieces of it would float.
    if state != "dark":
        m.box((1.8, 1.8, 1.0), (0, 1.9, 5.1), own_paint(state), narrow=(0.7, 0.7))
        for turn in (30, 150, 270):
            finger = [(0.3, 5.3), (1.7, 4.3), (1.3, 2.9), (1.1, 4.1), (0.3, 4.6)]
            m.slab(finger, 0.4, (0, 1.9, 0), "HULL_DARK", along="y", turn=turn)
    # What it is working on: the shell of a machine, between two rows of light.
    m.box((2.0, 3.2, 1.1), (0, -1.0, 0.3), own_paint(state), narrow=(0.4, 0.55), shift=(0, 0.4))
    for x in (-2.4, 2.4):
        m.box((0.4, 4.2, 0.2), (x, -1.0, 0.3), light)
    if state == "turned":
        m.box((5.4, 1.5, 0.12), (0, -2.9, 0.3), "HULL")
        our_sign(m, (4.3, -3.4, 0.3))
    return m


def repair_bay_turned() -> Model:
    """The repair bay, now the player's."""
    return repair_bay("turned")


def repair_bay_broken() -> Model:
    """Half the arch still stands, like a hook. The rest lies on the floor."""
    m = repair_bay("dark")
    m.name = "repair_bay_broken"
    m.break_off((-0.5, 0, 5.2), (1, 0, 1.3))
    m.slab([(-1.9, 0), (-1.5, 1.0), (1.4, 1.2), (2.1, 0)], 1.2, (2.6, -1.8, 0.3), "HULL_DARK", along="y", turn=-35)
    m.rubble([(-2.6, -3.4, 1.2), (0.6, 1.9, 1.5), (4.0, 2.9, 1.2)], "OLD_RUST", z=0.3)
    return m


def factory(state: str = "working") -> Model:
    """The main site. Signature: a crown of blades that fans out over a stepped tower with a wide, dark mouth."""
    m, light = begin("factory", "sites", 2500, state)
    floor(m, both([(2.6, -5.8), (5.9, -3.4), (5.9, 4.4), (3.0, 5.8)]))
    # Two steps and the top.
    m.box((9.8, 7.0, 2.3), (0, 0.4, 0.3), "HULL_DARK", narrow=(0.86, 0.84), shift=(0, 0.2))
    m.box((6.6, 4.2, 1.7), (0, 0.7, 2.6), "HULL_DARK", narrow=(0.8, 0.8), shift=(0, 0.2))
    m.box((3.6, 2.2, 0.9), (0, 1.1, 4.3), "HULL_DARK", narrow=(0.6, 0.6), shift=(0, 0.2))
    for wide, y, z in ((8.7, -2.45, 2.6), (5.5, -0.85, 4.3)):
        m.box((wide, 0.4, 0.2), (0, y + 0.15, z), own_paint(state))
    # The crown: each blade is wide at its middle and ends in a point.
    for lean, reach, y in ((0, 7.0, 3.9), (-32, 7.0, 4.15), (32, 7.0, 4.15), (-64, 6.2, 4.4), (64, 6.2, 4.4)):
        a = math.radians(lean)
        blade = [(-0.6, 0), (-1.25, reach * 0.55), (0, reach), (1.25, reach * 0.55), (0.6, 0)]
        ridge = [(-0.3, reach * 0.4), (0, reach * 0.93), (0.3, reach * 0.4)]
        for outline, thick, colour in ((blade, 0.6, "ASH_DARK"), (ridge, 0.8, light)):
            m.slab([(x * math.cos(a) + z * math.sin(a), 1.0 + z * math.cos(a) - x * math.sin(a)) for x, z in outline],
                   thick, (0, y, 0), colour, along="y")
    # The mouth, between two jaws.
    m.slab([(-4.0, 0.3), (-3.3, 2.9), (-1.0, 2.9), (-1.0, 0.3)], 6.4, (0, 0, 0), own_paint(state))
    m.box((4.8, 0.7, 2.0), (0, -3.85, 0.32), "ASH_DARK")
    for x in (-3.3, 3.3):
        m.slab([(-5.4, 0.3), (-3.4, 3.4), (-1.6, 3.2), (-1.6, 0.3)], 0.8, (x, 0, 0), "HULL_DARK")
    # A row of windows.
    for x in (-2.1, -0.7, 0.7, 2.1):
        m.box((0.9, 0.5, 0.75), (x, -1.24, 3.1), light, shift=(0, 0.2))
    if state == "turned":
        m.box((5.8, 3.7, 0.3), (0, 0.88, 4.08), "HULL", narrow=(0.96, 0.96))
        our_sign(m, (4.35, -1.6, 0.3), 1.15)
    return m


def factory_turned() -> Model:
    """The factory, now the player's."""
    return factory("turned")


def factory_broken() -> Model:
    """The top and most of the crown are gone. The mouth is what is left."""
    m = factory("dark")
    m.name = "factory_broken"
    m.break_off((0, 1, 3.4), (0.5, -0.12, 1))
    m.rubble([(4.4, 0.6, 1.9), (3.9, -3.9, 1.3), (-4.6, -2.9, 1.3), (0.4, -4.7, 1.1)], "HULL_DARK", z=0.3)
    m.slab([(-2.6, 0), (0, 0.95), (3.0, 0)], 0.7, (3.6, 3.2, 0.9), "OLD_RUST", along="y", turn=-55)
    return m


def topple(m: Model, name: str, degrees: float, axis: str, move: Point) -> Model:
    """Tips a dead machine over and cuts off what would be under the ground."""
    m.name = name
    m.whole.transform(Matrix.Translation(move) @ Matrix.Rotation(math.radians(degrees), 4, axis))
    m.whole.normal_update()
    m.break_off((0, 0, 0), (0, 0, -1))
    return m


def sentry(state: str = "working") -> Model:
    """Guards a post. Signature: it stands upright, a tall blade on four jointed legs, with one eye slit."""
    m, light = begin("sentry", "machines", 1000, state)
    for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        m.tube([(x * 0.25, y * 0.2, 1.4), (x * 0.75, y * 0.6, 1.5), (x * 0.95, y * 0.85, 0)], 0.16, "ASH_DARK", sides=4, caps=True)
    m.box((0.6, 0.6, 0.5), (0, 0, 1.15), own_paint(state), narrow=(1.3, 1.3))
    # The head, wide at the eye and sharp at the front.
    m.slab([(0, -1.1), (0.62, -0.1), (0.4, 0.7), (-0.4, 0.7), (-0.62, -0.1)], 0.6, (0, 0, 1.65), "HULL_DARK", along="z")
    m.slab([(0, -1.22), (0.72, -0.1), (0.5, -0.1), (0, -0.85), (-0.5, -0.1), (-0.72, -0.1)], 0.22, (0, 0, 1.88), light, along="z")
    # The blade on its back.
    m.slab([(-0.6, 2.25), (0.6, 2.25), (0.95, 3.1), (0.5, 3.1)], 0.3, (0, 0, 0), own_paint(state))
    if state == "turned":
        m.slab([(-0.3, 0), (0.3, 0), (0.42, 0.5), (-0.42, 0.5)], 0.12, (0, 0.2, 2.25), "HULL", along="z")
        our_sign(m, (0.45, 0.45, 2.2), 0.4)
    return m


def sentry_turned() -> Model:
    """A sentry that now guards the player."""
    return sentry("turned")


def sentry_dark() -> Model:
    """A sentry lying on its side with its legs in the air."""
    return topple(sentry("dark"), "sentry_dark", 78, "Y", (-1.2, 0, 0.45))


def hauler(state: str = "working") -> Model:
    """Carries slag home. Signature: long and low, a wedge at the front and an open bed with claws at the back."""
    m, light = begin("hauler", "machines", 1000, state)
    for x in (-0.85, 0.85):
        m.slab([(-1.5, 0), (-1.9, 0.45), (-1.4, 0.7), (1.5, 0.7), (1.9, 0.45), (1.5, 0)], 0.45, (x, 0, 0), "ASH_DARK")
    m.slab([(-2.1, 0.25), (-0.3, 1.25), (0.1, 1.25), (0.1, 0.25)], 1.3, (0, 0, 0), "HULL_DARK")
    m.slab([(-2.0, 0.42), (-0.35, 1.34), (-0.35, 1.1), (-2.0, 0.2)], 0.22, (0, 0, 0), light)
    m.box((1.3, 0.25, 0.2), (0, -0.2, 1.2), light)
    # The bed is open, so that a piece of slag can lie in it.
    m.box((1.3, 1.9, 0.2), (0, 1.0, 0.4), own_paint(state))
    for side in (-1, 1):
        for y in (0.55, 1.6):
            m.slab([(side * a, b) for a, b in ((0.6, 0.65), (1.1, 1.0), (0.8, 1.75), (0.85, 1.05), (0.45, 0.72))],
                   0.3, (0, y, 0), "HULL_DARK", along="y")
    if state == "turned":
        m.slab([(-1.45, 0.62), (-1.45, 0.74), (-0.75, 1.13), (-0.75, 1.0)], 1.34, (0, 0, 0), "HULL")
        our_sign(m, (0.45, -0.2, 1.1), 0.35)
    return m


def hauler_turned() -> Model:
    """A hauler that now carries slag to the player."""
    return hauler("turned")


def hauler_dark() -> Model:
    """A hauler tipped over sideways, with a corner of its nose torn off."""
    m = hauler("dark")
    m.break_off((0.1, -0.9, 0.6), (0.8, -0.7, 0.3))
    topple(m, "hauler_dark", -34, "Y", (0, 0, 0.15))
    m.rubble([(0.9, -1.6, 0.7), (-0.1, -2.1, 0.5)], "OLD_RUST")
    return m


def mender(state: str = "working") -> Model:
    """Repairs the factory. Signature: a small spider, legs splayed all round, with a long arm folded over its back."""
    m, light = begin("mender", "machines", 1000, state)
    for turn in (20, 60, 120, 160, 200, 240, 300, 340):
        x, y = math.cos(math.radians(turn)), math.sin(math.radians(turn))
        m.tube([(x * 0.2, y * 0.2, 0.6), (x * 0.8, y * 0.8, 0.95), (x * 1.3, y * 1.3, 0)], 0.13, "ASH_DARK",
               sides=3, caps=True)
    m.slab([(0, -0.8), (0.55, 0), (0.35, 0.65), (-0.35, 0.65), (-0.55, 0)], 0.45, (0, 0, 0.45), "HULL_DARK", along="z")
    m.box((0.5, 0.2, 0.14), (0, -0.42, 0.85), light)
    # The arm goes back, up and forward again to the torch.
    m.tube([(0, 0.3, 0.8), (0, 1.0, 1.5), (0, -0.7, 1.7)], 0.16, own_paint(state), sides=4, caps=True)
    m.box((0.42, 0.5, 0.36), (0, -0.85, 1.52), light)
    if state == "turned":
        m.box((0.7, 0.4, 0.1), (0, 0.1, 0.86), "HULL")
        our_sign(m, (0.3, 0.35, 0.85), 0.35)
    return m


def mender_turned() -> Model:
    """A mender that now works for the player."""
    return mender("turned")


def mender_dark() -> Model:
    """A mender on its back, with its legs in the air."""
    return topple(mender("dark"), "mender_dark", 160, "X", (0, 0.2, 1.0))


def marcher(state: str = "working") -> Model:
    """Walks to the landing pad and beats on it. Signature: a hunched back on two heavy legs, pushing a wide ram with two horns."""
    m, light = begin("marcher", "machines", 1000, state)
    # Caught in the middle of a step.
    for side, step in ((-1, -0.5), (1, 0.55)):
        m.tube([(side * 0.4, 0.35, 1.5), (side * 1.3, 0.75 + step, 1.35), (side * 1.45, 0.35 + step, 0.2)], 0.22, "ASH_DARK", sides=4, caps=True)
        m.slab([(0.8 + step, 0), (0.65 + step, 0.35), (0.1 + step, 0.35), (-0.45 + step, 0)], 0.6, (side * 1.45, 0, 0), "HULL_DARK")
    # The back slopes down to a sharp tail.
    m.slab([(-1.0, 1.0), (-0.95, 1.85), (-0.1, 2.35), (1.6, 1.35), (0.7, 1.0)], 1.15, (0, 0, 0), "HULL_DARK")
    for side in (-1, 1):
        # Two lit lines along the back: no other machine has a pair.
        m.slab([(-0.95, 1.7), (-0.97, 1.96), (-0.1, 2.47), (1.0, 1.82), (1.0, 1.6), (-0.1, 2.2)], 0.24, (side * 0.38, 0, 0), light)
        m.tube([(side * 0.5, -0.5, 1.45), (side * 0.95, -1.35, 0.95)], 0.17, "ASH_DARK", sides=4, caps=True)
    # Plates along the spine.
    for y, z, tall in ((-0.45, 2.1, 0.75), (0.25, 2.1, 0.7), (0.9, 1.7, 0.55)):
        m.slab([(y - 0.25, z), (y + 0.3, z), (y + 0.55, z + tall)], 0.16, (0, 0, 0), own_paint(state))
    # The ram: a crescent that leans on what it hits, and its horns are what is left of the paint.
    m.slab(both([(0.95, -1.6), (1.3, -1.8), (1.2, -1.2), (0.8, -1.1)]), 0.7, (0, 0, 0.6), "HULL_DARK", along="z")
    for side in (-1, 1):
        m.slab([(side * x, y) for x, y in ((0.95, -1.65), (1.65, -2.5), (1.6, -1.45), (1.1, -1.05))], 0.8, (0, 0, 0.58), own_paint(state), along="z")
    return m


def marcher_dark() -> Model:
    """A marcher that fell on its side: one leg is gone, and its ram has broken in two."""
    m = marcher("dark")
    m.break_off((0.75, -1.4, 0.9), (1, -0.5, 0))
    topple(m, "marcher_dark", -62, "Y", (0.7, 0, 0.55))
    m.slab([(-0.65, -0.3), (0.1, -0.35), (0.75, 0.25), (0.05, 0.2), (-0.6, 0.35)], 0.4, (1.5, -2.0, 0), "OLD_RUST", along="z", turn=35)
    m.rubble([(-1.3, -1.2, 0.6), (1.5, 0.9, 0.5)], "HULL_DARK")
    return m


# Machines of the waves that come after the marcher. Up to 40 stand on the map, so they are as light as it is.


def climber(state: str = "working") -> Model:
    """Climbs over walls. Signature: a small body in the middle of four long, hooked legs, a wide X from above.

    The hooks reach 0.3 m below its feet, so that they hold on to the edges of a wall and sink into the ground.
    """
    m, light = begin("climber", "machines", 1000, state)
    for side in (-1, 1):
        for ahead, far in ((-1, 1.9), (1, 1.6)):
            # The upper half of each leg is painted, so that the X shows on dark ground.
            m.tube([(side * 0.35, ahead * 0.45, 1.15), (side * 1.35, ahead * 1.3, 2.1)], 0.25, own_paint(state), sides=4, caps=True)
            m.tube([(side * 1.3, ahead * 1.25, 2.1), (side * 2.25, ahead * far, 0.9), (side * 2.0, ahead * (far - 0.15), -0.3)], 0.2, "HULL_DARK", sides=4, caps=True)
    m.slab(both([(0.25, -1.15), (0.62, -0.35), (0.45, 0.6), (0.15, 1.1)]), 0.6, (0, 0, 0.85), "HULL_DARK", along="z")
    m.slab([(-0.95, 1.45), (0.7, 1.45), (0.1, 1.85), (-0.5, 1.85)], 0.45, (0, 0, 0), "ASH_DARK")
    # One long, thin light from side to side, so that it can be told from the other small machines from far away.
    m.box((2.8, 0.42, 0.2), (0, -0.2, 1.8), light)
    return m


def climber_dark() -> Model:
    """On its back, with its legs pulled in like a dead spider's. Two of them are broken off."""
    m = Model("climber_dark", "machines", 1000, sharp=True)
    m.slab(both([(0.25, -1.15), (0.62, -0.35), (0.45, 0.6), (0.15, 1.1)]), 0.6, (0, 0, 0.0), "HULL_DARK", along="z", turn=25)
    for x, y, tall in ((-1, -1, 1), (1, 1, 1), (-1, 1, 0.75)):
        m.tube([(x * 0.3, y * 0.4, 0.5), (x * 1.15, y * 1.0, 1.35 * tall), (x * 0.5, y * 0.7, 1.9 * tall)], 0.15, "HULL_DARK", sides=4, caps=True)
    m.tube([(1.0, -0.8, 0.15), (2.1, -1.5, 0.25), (2.3, -2.1, 0.1)], 0.15, "HULL_DARK", sides=4, caps=True)
    m.rubble([(-1.6, 0.2, 0.5), (1.5, -0.3, 0.45)], "OLD_RUST")
    return m


ROOF = [(0, -4.0), (2.3, -3.2), (3.6, -1.0), (3.6, 1.6), (2.0, 3.3), (0, 2.6)]


def roof(m: Model, paint: str) -> None:
    """A flat shield over its back: two halves that slope a little from a ridge, with torn plates round the edge."""
    for side in (-1, 1):
        part = [(side * x, y) for x, y in ROOF]
        m.slab(part, 0.35, (0, 0, 3.0), "HULL_DARK", along="z")
        m.slab([(side * x * 0.72, y * 0.72 - 0.1) for x, y in ROOF], 0.18, (0, 0, 3.35), "ASH_DARK", along="z")
        for (ax, ay), (bx, by) in (((2.3, -3.2), (3.6, -1.0)), ((3.6, -1.0), (3.6, 1.6)), ((3.6, 1.6), (2.0, 3.3))):
            m.slab([(side * ax, ay), (side * bx, by), (side * (bx * 0.84), by * 0.84), (side * (ax * 0.84), ay * 0.84)], 0.22, (0, 0, 3.3), paint, along="z")


def roofback(state: str = "working") -> Model:
    """Carries a roof that other machines walk beside. Signature: one wide, flat shield on six short legs, twice as wide as a marcher."""
    m, light = begin("roofback", "machines", 1000, state)
    roof(m, own_paint(state))
    m.slab([(-2.4, 1.1), (-2.0, 2.2), (-1.2, 3.0), (1.8, 3.0), (2.2, 1.3), (1.0, 0.9)], 1.7, (0, 0, 0), "HULL_DARK")
    for side in (-1, 1):
        for y, step in ((-1.7, -0.35), (0.1, 0.3), (1.7, -0.2)):
            m.tube([(side * 0.7, y, 1.8), (side * 2.2, y + step, 2.0), (side * 2.5, y + step * 1.5, 0.15)], 0.27, "ASH_DARK", sides=4, caps=True)
            m.box((0.8, 1.0, 0.25), (side * 2.5, y + step * 1.5, 0), "HULL_DARK", narrow=(0.7, 0.6))
        # Two lit seams that meet at the front: a wide V on a dark roof.
        m.slab([(0, -2.65), (0, -2.15), (side * 1.9, 0.75), (side * 2.2, 0.55)], 0.1, (0, 0, 3.5), light, along="z")
    m.box((1.0, 0.2, 0.3), (0, -2.45, 1.5), light)
    return m


def roofback_dark() -> Model:
    """Down on the ground: the roof has split along its ridge, and one half stands on its edge."""
    m = Model("roofback_dark", "machines", 1000, sharp=True)
    roof(m, "OLD_RUST")
    m.break_off((0.15, 0, 3), (1, 0.1, 0))
    topple(m, "roofback_dark", -16, "Y", (0.3, 0, -2.4))
    m.slab([(-2.4, 0), (-2.0, 1.0), (1.8, 1.2), (2.2, 0.0)], 1.7, (0.9, 0, 0), "HULL_DARK")
    m.slab([(1.2, 0), (1.5, 0), (3.2, 2.1), (2.9, 2.25)], 4.6, (0, 0.3, 0), "HULL_DARK", along="y", turn=-8)
    m.tube([(1.4, -2.0, 0.4), (2.8, -3.2, 0.2)], 0.27, "ASH_DARK", sides=4, caps=True)
    m.rubble([(3.3, -1.8, 0.9), (-0.5, 3.4, 0.8)], "OLD_RUST")
    return m


def lobber_base(state: str = "working") -> Model:
    """What a lobber walks and stands on. Signature with its tube: a three-pointed star with a wide, open tube in the middle and a lit ring round its mouth."""
    m, light = begin("lobber_base", "machines", 1000, state)
    for way in range(3):
        # One leg points ahead, and two brace it from behind.
        turn = way * 120
        a = math.radians(turn - 90)
        c, d = math.cos(a), math.sin(a)
        m.tube([(0.7 * c, 0.7 * d, 1.0), (1.75 * c, 1.75 * d, 1.35), (2.3 * c, 2.3 * d, 0.2)], 0.28, "HULL_DARK", sides=4, caps=True)
        m.slab([(-0.75, 0), (0.45, 0), (0.1, 0.4), (-0.5, 0.25)], 1.1, (2.38 * c, 2.38 * d, 0), own_paint(state), turn=turn)
    m.slab([(1.25 * math.cos(a), 1.25 * math.sin(a)) for a in (math.radians(30 + step * 60) for step in range(6))], 0.75, (0, 0, 0.75), "HULL_DARK", along="z")
    for side in (-1, 1):
        # On the sides, below the tube, which covers the top at some angles.
        m.box((0.16, 0.6, 0.22), (side * 1.1, 0, 1.05), light)
    m.whole.transform(Matrix.Scale(1.2, 4))
    return m


def tube(m: Model, paint: str, light: str, ring: range | None = None) -> None:
    """A thick, square tube, drawn upright on the origin, with a black mouth. `ring` is what is left of the lit ring round it."""
    m.lathe([(1.5, 0), (1.25, 0.6), (1.25, 2.3), (1.7, 2.6), (1.7, 3.0), (1.25, 3.0), (1.1, 2.0), (0, 2.0)], (0, 0, 0),
            ["HULL_DARK", "HULL_DARK", "HULL_DARK", paint, paint, "ASH_DARK", "ASH_DARK"], sides=4)
    hoop(m, 2.0, 1.6, 0.25, (0, 0, 3.0), light, along="z", parts=8, keep=ring)


def lobber_top(state: str = "working") -> Model:
    """The tube, which turns. It stands on the origin, and the game lifts it 1.8 m to the top of `lobber_base`. It leans to the front."""
    m, light = begin("lobber_top", "machines", 1000, state)
    tube(m, own_paint(state), light)
    m.whole.transform(Matrix.Translation((0, 0.35, 0.1)) @ Matrix.Rotation(math.radians(24), 4, "X"))
    m.whole.normal_update()
    m.slab([(0.2, 0), (1.2, 0), (1.0, 0.9), (0.6, 1.0)], 1.2, (0, 0, 0), "ASH_DARK")
    return m


def lobber_dark() -> Model:
    """Two of its legs have folded, and the tube lies in front of it."""
    m = lobber_base("dark")
    m.break_off((0, 0.5, 0.9), (-0.6, 0.7, 0.35))
    topple(m, "lobber_dark", 14, "X", (0, 0, -0.35))
    before = set(m.whole.verts)
    tube(m, "OLD_RUST", "ASH_DARK", range(0, 4))
    place = Matrix.Translation((1.7, 0.9, 1.0)) @ Matrix.Rotation(math.radians(35), 4, "Z") @ Matrix.Rotation(math.radians(86), 4, "X")
    for corner in m.whole.verts:
        if corner not in before:
            corner.co = place @ corner.co
    m.whole.normal_update()
    m.tube([(-0.8, 1.2, 0.2), (-2.4, 2.0, 0.2)], 0.28, "HULL_DARK", sides=4, caps=True)
    m.rubble([(-1.6, 0.3, 0.7), (0.3, 2.0, 0.6)], "HULL_DARK")
    return m


MODELS = [
    depot, depot_turned, depot_broken, guard_post, guard_post_turned, guard_post_broken,
    repair_bay, repair_bay_turned, repair_bay_broken, factory, factory_turned, factory_broken,
    sentry, sentry_turned, sentry_dark, hauler, hauler_turned, hauler_dark, mender, mender_turned, mender_dark,
    marcher, marcher_dark, climber, climber_dark, roofback, roofback_dark, lobber_base, lobber_top, lobber_dark,
]
