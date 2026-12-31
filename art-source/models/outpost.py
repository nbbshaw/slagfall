"""The command outpost, which the player protects: a landing pad with a small base on its far side.

It is as wide as the landing pad of the rules, 20 m, so the front stays flat and clear for crews and landings.
"""

import math

from colony import cut, door, lamp
from kit import FOOTING, Model

FOLDER = "outpost"
PAD = (0, -3.4)  # The middle of the landing circle.


def deck(m: Model, lit: bool, out: tuple[int, ...] = ()) -> None:
    """The flat floor, as low as the plain landing pad, and the landing circle on it. `out` lists lamps that are broken."""
    # The rules say how wide it is from flat side to flat side.
    wide = 10 / math.cos(math.radians(180 / 24))
    m.lathe([(wide, -FOOTING), (wide, 0.06), (wide - 0.7, 0.1), (0, 0.1)], (0, 0, 0), ["HULL_DARK", "HULL", "HULL_DARK"], sides=24)
    x, y = PAD
    m.lathe([(5.5, 0.12), (5.0, 0.12)], (x, y, 0), "HULL", sides=24)
    m.lathe([(2.5, 0.12), (2.15, 0.12)], (x, y, 0), "HULL", sides=16)
    for step in range(8):
        a = math.radians(step * 45 + 22.5)
        m.box((0.9, 0.34, 0.06), (x + 5.25 * math.cos(a), y + 5.25 * math.sin(a), 0.11), lamp(lit and step not in out), turn=math.degrees(a) + 90, bevel=0)
    for step in range(4):
        a = math.radians(step * 90 + 45)
        m.box((1.7, 0.26, 0.03), (x + 3.75 * math.cos(a), y + 3.75 * math.sin(a), 0.1), "PAINT", turn=math.degrees(a), bevel=0)


def hall(m: Model, lit: bool) -> None:
    """Where crews take shelter: a low, wide bunker under steep armour, with one big lit door."""
    m.box((8.4, 4.4, 1.1), (-1.9, 5.7, 0.05), "HULL_DARK", narrow=(0.95, 0.9), bevel=0.12)
    m.slab([(3.8, 0.1), (7.7, 0.1), (7.4, 3.9), (7.1, 4.0), (4.0, 2.8)], 7.6, (-1.9, 0, 0), "HULL", bevel=0.1)
    m.armour(8.4, (3.2, 2.72), (7.4, 4.5), (-1.9, 0), thick=0.36, ribs=5, panel=(0.26, 0.45, 1.5, 2.2))
    m.box((8.4, 0.7, 0.7), (-1.9, 7.35, 4.2), "HULL_DARK", narrow=(0.96, 0.6), bevel=0.1)
    for x in (-5.9, -3.9, 0.1, 2.1):
        m.slab([(3.1, 0.1), (3.9, 0.1), (3.95, 3.0), (3.4, 2.85)], 0.42, (x, 0, 0), "HULL_DARK", bevel=0.08)
    m.box((3.0, 0.5, 2.5), (-1.9, 3.75, 0.1), "HULL", bevel=0.08)
    m.box((2.3, 0.16, 1.9), (-1.9, 3.45, 0.14), lamp(lit))
    m.box((0.14, 0.12, 1.9), (-1.9, 3.36, 0.14), "HULL_DARK")
    m.slab([(1.9, 0.08), (3.6, 0.08), (3.6, 0.16)], 3.0, (-1.9, 0, 0), "HULL", bevel=0)


def tower(m: Model, lit: bool) -> None:
    """The control tower. Its lit band of windows under a wide hat is what tells the outpost apart from far away."""
    at = (4.9, 5.0, 0)
    m.lathe([(2.5, 0), (2.3, 1.1), (1.55, 1.7), (1.25, 5.2), (2.1, 6.1), (2.1, 6.5)], at,
            ["HULL_DARK", "HULL_DARK", "HULL", "HULL_DARK", "PAINT"], sides=8)
    m.lathe([(1.95, 6.5), (2.35, 7.9)], at, lamp(lit), sides=8)
    m.lathe([(2.4, 7.85), (2.4, 8.15), (1.3, 8.7), (0.6, 8.8), (0, 8.8)], at, ["HULL", "HULL", "HULL_DARK", "HULL_DARK"], sides=8)
    m.ribs([(2.6, 0), (2.4, 1.1), (1.62, 1.7), (1.3, 5.2), (2.2, 6.1)], at, 4, 0.2, start=45)
    m.ribs([(2.01, 6.4), (2.42, 7.95)], at, 8, 0.1)
    m.drum(0.16, 2.6, (at[0], at[1], 8.5), "HULL_DARK", sides=5)
    m.box((1.5, 0.12, 0.14), (at[0], at[1], 10.2), "HULL", bevel=0)
    m.box((0.9, 0.12, 0.14), (at[0], at[1], 10.75), "HULL", bevel=0)
    door(m, at[0], at[1] - 2.35, 0.05)


def generator(m: Model) -> None:
    """The power for the first two shields: a squat, ribbed drum with a thick cable to the hall."""
    at = (-7.3, 2.0, 0)
    m.lathe([(1.35, 0), (1.35, 1.5), (1.5, 1.5), (1.5, 1.85), (1.1, 2.2), (0, 2.25)], at,
            ["HULL_DARK", "PAINT", "PAINT", "HULL", "HULL_DARK"], sides=10)
    m.ribs([(1.45, 0), (1.45, 1.5)], at, 5, 0.15)
    m.tube([(-6.6, 2.7, 1.0), (-6.0, 3.6, 1.0), (-5.4, 4.4, 1.3)], 0.22, "ASH_DARK", sides=6)


CRANE = (7.3, 0.4, 0.75)  # Where the crane turns, on a stand of its own. In the game this is Vector3(7.3, 0.75, -0.4).


def crane_stand(m: Model) -> None:
    """The part of the crane that stands still, and the crates that it has set down."""
    x, y, top = CRANE
    m.lathe([(1.05, 0), (0.95, top), (0, top)], (x, y, 0), ["HULL_DARK", "HULL"], sides=8)
    m.bolts(4, 0.72, top, 0.11, at=(x, y), colour="HULL_DARK", start=45)
    m.box((1.2, 1.2, 0.95), (7.6, 2.8, 0.1), "HULL", turn=14, bevel=0.06)
    m.box((0.9, 0.9, 0.7), (6.5, 2.3, 0.1), "HULL", top="PAINT", turn=-20, bevel=0.06)


def outpost_crane() -> Model:
    """The part of the crane that turns. It stands on the origin, its arm points to the left, and the game places it at `CRANE`."""
    m = Model("outpost_crane", FOLDER, 1000)
    m.drum(0.62, 0.3, (0, 0, 0), "HULL_DARK", sides=8, bevel=0.05)
    m.box((0.62, 0.62, 2.7), (0, 0, 0.25), "HULL", narrow=(0.7, 0.7), bevel=0.06)
    # The arm rises towards its tip, with a heavy block at the back.
    m.slab([(1.5, 2.55), (1.5, 2.95), (-4.3, 3.75), (-4.3, 3.5), (-0.5, 2.55)], 0.46, (0, 0, 0), "PAINT", along="y", bevel=0.05)
    m.box((0.95, 0.9, 0.85), (1.45, 0, 2.2), "HULL_DARK", bevel=0.08)
    m.box((0.7, 0.62, 0.85), (-0.2, -0.62, 1.35), "HULL", bevel=0.06)
    m.box((0.46, 0.08, 0.4), (-0.2, -0.96, 1.62), "LAMP")
    m.tube([(-4.05, 0, 3.55), (-4.05, 0, 2.0)], 0.05, "ASH_DARK", sides=4)
    m.box((0.46, 0.46, 0.36), (-4.05, 0, 1.7), "HULL_DARK", bevel=0.05)
    m.tube([(-4.05, 0, 1.75), (-4.3, 0, 1.45), (-4.0, 0, 1.25)], 0.07, "HULL", sides=4, caps=True)
    return m


def command_outpost(lit: bool = True) -> Model:
    """What the player protects. Its signature is a wide, flat landing circle in front of a long roof and one tall, lit tower."""
    m = Model("command_outpost", FOLDER, 6000)
    deck(m, lit)
    hall(m, lit)
    tower(m, lit)
    generator(m)
    crane_stand(m)
    return m


def command_outpost_damaged() -> Model:
    """Hit, but still standing: the left end of the roof is torn off, the tower has lost its light and half the lamps are out."""
    m = Model("command_outpost_damaged", FOLDER, 6000)
    hall(m, True)
    cut(m, (-3.9, 5, 3.0), (-1, -0.15, 0.75))
    deck(m, True, out=(0, 3, 4, 5))
    tower(m, False)
    generator(m)
    crane_stand(m)
    m.rubble([(-4.9, 4.9, 1.6), (-5.6, 6.2, 1.3), (-3.8, 2.4, 1.1), (3.0, 2.0, 0.9)], "HULL", z=0.1)
    m.rubble([(-5.2, 2.0, 1.0)], "PAINT", z=0.1)
    m.tube([(-5.6, 3.6, 0.3), (-4.4, 5.4, 2.4)], 0.2, "HULL_DARK", sides=4, caps=True)
    return m


def command_outpost_broken() -> Model:
    """The run is lost: the tower has snapped, the roof is torn open and every light is out."""
    m = Model("command_outpost_broken", FOLDER, 6000)
    hall(m, False)
    tower(m, False)
    cut(m, (3.2, 5, 3.2), (0.45, -0.1, 1))
    deck(m, False)
    generator(m)
    crane_stand(m)
    # The head of the tower lies on the landing circle.
    m.lathe([(2.2, -0.3), (2.3, 0.7), (2.6, 0.7), (2.6, 1.0), (1.4, 1.7), (0, 1.75)], (3.4, -1.6, 0.1),
            ["ASH_DARK", "HULL", "HULL", "HULL_DARK", "HULL_DARK"], sides=8)
    m.tube([(1.4, -2.6, 0.7), (-2.4, -4.6, 0.3)], 0.16, "HULL_DARK", sides=5, caps=True)
    m.rubble([(4.6, 1.6, 1.8), (2.4, 1.2, 1.3), (6.4, 0.6, 1.2), (0.4, 1.4, 1.1), (5.6, -2.8, 1.0)], "HULL", z=0.05)
    m.rubble([(3.4, 2.6, 1.3), (-0.6, 0.4, 0.9)], "PAINT", z=0.05)
    return m


MODELS = [command_outpost, command_outpost_damaged, command_outpost_broken, outpost_crane]
