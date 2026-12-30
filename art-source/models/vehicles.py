"""The truck that carries a crew."""

from kit import Model


def body(m: Model, lit: bool) -> None:
    """The chassis on six wheels, a short cab in front, and an open bed with two benches."""
    m.box((1.9, 4.8, 0.5), (0, 0, 0.65), "HULL_DARK", bevel=0.08)
    for y in (-1.6, 0.35, 1.7):
        for side in (-1, 1):
            m.drum(0.62, 0.5, (side * 1.05, y, 0.62), "ASH_DARK", sides=8, axis="x")
    m.box((2.2, 1.7, 1.35), (0, -1.45, 1.15), "HULL", top="HULL_DARK", narrow=(0.85, 0.7), shift=(0, 0.15), bevel=0.1)
    m.slab([(-2.36, 1.55), (-2.2, 1.55), (-1.98, 2.2), (-2.14, 2.2)], 1.7, (0, 0, 0), "LAMP" if lit else "ASH_DARK")
    m.box((2.3, 0.3, 0.4), (0, -2.45, 0.75), "RUST")
    m.box((2.2, 2.85, 0.15), (0, 0.95, 1.15), "ASH_DARK")
    for side in (-1, 1):
        m.box((0.45, 2.7, 0.45), (side * 0.87, 0.95, 1.2), "HULL")


def truck() -> Model:
    """On the road with a crew in it. Its signature is a long bed behind a short cab with a lit window, and an arch with a lamp."""
    m = Model("truck", "vehicles", 1200)
    body(m, True)
    m.slab([(-1.1, 1.2), (-0.8, 1.2), (-0.65, 2.75), (0.65, 2.75), (0.8, 1.2), (1.1, 1.2), (0.9, 3.05), (-0.9, 3.05)], 0.35,
           (0, -0.35, 0), "RUST", along="y")
    m.box((0.6, 0.3, 0.25), (0, -0.4, 3.05), "LAMP")
    m.box((2.2, 0.2, 0.55), (0, 2.38, 1.15), "HULL")
    return m


def truck_empty() -> Model:
    """Parked, with nobody in it: dark, with its arch folded flat on the bed and its tail let down to the ground."""
    m = Model("truck_empty", "vehicles", 1200)
    body(m, False)
    m.slab([(-1.1, 0.0), (-0.8, 0.0), (-0.65, 1.5), (0.65, 1.5), (0.8, 0.0), (1.1, 0.0), (0.9, 1.8), (-0.9, 1.8)], 0.2,
           (0, 0.1, 1.66), "RUST", along="z")
    m.slab([(2.35, 1.0), (2.35, 1.2), (3.6, 0.15), (3.6, 0.0)], 1.9, (0, 0, 0), "HULL")
    return m


def truck_broken() -> Model:
    """Wrecked: the bed is torn off at an angle, a wheel lies beside it, and the lights are out."""
    m = Model("truck_broken", "vehicles", 1200)
    body(m, False)
    m.break_off((0, 0.9, 0.9), (0.45, 1, 0.15))
    m.drum(0.62, 0.45, (1.9, 1.5, 0.0), "ASH_DARK", sides=8)
    m.box((1.7, 1.2, 0.35), (-0.4, 2.3, 0.0), "HULL_DARK", turn=28, shift=(0.2, 0.1))
    m.box((0.35, 1.5, 0.35), (1.0, 2.4, 0.0), "HULL", turn=-40)
    m.rubble([(-1.7, 1.2, 0.7)], "RUST")
    return m


MODELS = [truck, truck_empty, truck_broken]
