"""The posts that hold a shield up. The game draws the dome of the shield itself."""

import math

from kit import Model

TALL = 4.2


def post(m: Model, lit: bool = True, tall: float = TALL) -> None:
    """What every shield post has: a foot, a mast and a ball on top. The ball is its signature."""
    m.round_base(2.0, sides=8)
    m.lathe([(1.5, 0.3), (1.35, 1.0), (0.55, 1.5), (0.45, tall - 0.9)], (0, 0, 0), ["HULL", "HULL_DARK", "HULL"], sides=8)
    m.ribs([(1.72, 0.2), (1.45, 1.05), (0.62, 1.55), (0.5, tall - 1.1)], (0, 0, 0), 4, 0.17, start=45)
    m.bolts(8, 1.75, 0.3, 0.1)
    m.lathe([(0.5, tall - 1.2), (1.05, tall - 0.75), (1.05, tall - 0.35), (0.6, tall), (0, tall + 0.08)], (0, 0, 0),
            ["HULL_DARK", "PAINT", "HULL", "HULL"], sides=8)
    m.ribs([(1.07, tall - 0.75), (1.08, tall - 0.35), (0.62, tall + 0.03)], (0, 0, 0), 8, 0.09)
    m.box((1.0, 0.3, 0.55), (0, -1.42, 0.4), "HULL_DARK", bevel=0.05)
    m.box((0.8, 0.12, 0.35), (0, -1.58, 0.5), "LAMP" if lit else "ASH_DARK")


def shield(name: str = "shield") -> Model:
    """Holds up a shield. Its signature is a ball on a post."""
    m = Model(name, "defences", 2500)
    post(m)
    return m


def shield_tuned_dome() -> Model:
    """Slightly stronger: three short struts prop up the foot, a triangle from above, and a collar holds the mast."""
    m = shield("shield_tuned_dome")
    for turn in (0, 120, 240):
        a = math.radians(turn)
        m.slab([(1.0, -1.5), (2.7, -1.5), (2.7, 0.6), (1.0, 2.1), (0.4, 2.1)], 0.7, (0, 0, 0), "HULL", top="HULL_DARK", turn=turn)
        m.box((0.9, 0.45, 0.45), (-2.5 * math.sin(a), 2.5 * math.cos(a), 0.65), "PAINT", turn=turn)
    m.drum(0.75, 0.5, (0, 0, 2.0), "PAINT", sides=8)
    return m


def shield_wide_dome() -> Model:
    """For a much wider shield: a taller post with four long arms, a great cross from above."""
    m = Model("shield_wide_dome", "defences", 2500)
    post(m, tall=5.4)
    for turn in (45, 135, 225, 315):
        a = math.radians(turn)
        m.tube([(r * math.cos(a), r * math.sin(a), z) for r, z in ((0.9, 4.7), (2.2, 5.3), (3.7, 4.2))], 0.26, "HULL", sides=4, caps=True)
        m.drum(0.5, 0.7, (3.7 * math.cos(a), 3.7 * math.sin(a), 3.7), "PAINT", sides=6)
    return m


def shield_braced_dome() -> Model:
    """For a much stronger shield: six thick struts lean in on the post, a cogwheel from above."""
    m = shield("shield_braced_dome")
    for step in range(6):
        a = math.radians(step * 60 + 30)
        m.slab([(1.2, -1.5), (3.3, -1.5), (3.3, 0.9), (1.3, 3.0), (0.6, 3.0)], 0.75, (0, 0, 0), "HULL", top="HULL_DARK", turn=step * 60)
        m.box((0.95, 0.5, 0.5), (-3.1 * math.sin(a - math.pi / 6), 3.1 * math.cos(a - math.pi / 6), 0.95), "PAINT", turn=step * 60)
    return m


def shield_broken() -> Model:
    """The same wreck for every shield post: the mast has snapped, and its ball lies beside the foot."""
    m = Model("shield_broken", "defences", 2500)
    post(m, False)
    m.break_off((0, 0, 1.7), (0.4, -0.5, 1))
    m.tube([(0.6, -0.9, 1.0), (2.2, -2.2, 0.4)], 0.42, "HULL", sides=6, caps=True)
    m.lathe([(0.4, 0), (1.0, 0.35), (1.0, 0.8), (0.5, 1.2), (0, 1.25)], (2.9, -2.6, -0.1), ["HULL_DARK", "PAINT", "HULL", "ASH_DARK"], sides=8)
    m.rubble([(-1.9, -1.3, 0.8), (1.9, 0.8, 0.6)], "HULL")
    return m


MODELS = [shield, shield_tuned_dome, shield_wide_dome, shield_braced_dome, shield_broken]
