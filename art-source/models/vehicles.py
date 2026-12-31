"""The truck that carries a crew."""

from kit import Model


def body(m: Model, lit: bool) -> None:
    """The chassis on six wheels, a short armoured cab in front, and an open bed with two benches."""
    m.box((1.7, 4.8, 0.5), (0, 0, 0.7), "HULL_DARK", bevel=0.08)
    for y in (-1.6, 0.35, 1.7):
        for side in (-1, 1):
            m.drum(0.66, 0.5, (side * 1.02, y, 0.66), "ASH_DARK", sides=10, axis="x", bevel=0.08)
            m.drum(0.28, 0.56, (side * 1.02, y, 0.66), "HULL", sides=6, axis="x")
            m.slab([(y - 0.8, 1.0), (y - 0.45, 1.4), (y + 0.45, 1.4), (y + 0.8, 1.0), (y + 0.8, 1.14), (y + 0.5, 1.52), (y - 0.5, 1.52), (y - 0.8, 1.14)],
                   0.6, (side * 1.02, 0, 0), "HULL_DARK")
    # The cab leans back from its nose. People sit 2.2 metres tall in it.
    m.slab([(-2.45, 1.05), (-0.55, 1.05), (-0.55, 2.7), (-0.75, 2.85), (-1.55, 2.85), (-2.2, 1.95), (-2.45, 1.85)], 2.1, (0, 0, 0), "PAINT", bevel=0.1)
    m.slab([(-2.2, 2.0), (-1.58, 2.86), (-1.68, 2.93), (-2.3, 2.07)], 1.6, (0, 0, 0), "HULL_DARK", bevel=0)
    m.slab([(-2.18, 2.14), (-2.0, 2.39), (-2.08, 2.45), (-2.26, 2.2)], 1.3, (0, 0, 0), "LAMP" if lit else "ASH_DARK")
    for side in (-1, 1):
        m.slab([(-2.1, 1.9), (-1.62, 2.55), (-0.9, 2.55), (-0.9, 1.9)], 0.06, (side * 1.06, 0, 0), "ASH_DARK")
        m.box((0.24, 1.0, 0.14), (side * 0.6, -1.05, 2.84), "HULL_DARK")
    m.box((1.0, 0.7, 0.08), (0, -1.1, 2.84), "HULL")
    m.slab([(-2.7, 0.75), (-2.35, 0.75), (-2.35, 1.35), (-2.55, 1.35)], 2.3, (0, 0, 0), "HULL_DARK", bevel=0.07)
    m.box((2.2, 2.85, 0.15), (0, 0.95, 1.5), "ASH_DARK", bevel=0)
    for side in (-1, 1):
        m.slab([(-1.1, 0.0), (-0.72, 0.0), (-0.82, 0.62), (-1.18, 0.62)] if side < 0 else [(1.1, 0.0), (0.72, 0.0), (0.82, 0.62), (1.18, 0.62)],
               2.8, (0, 0.95, 1.55), "HULL", along="y", bevel=0.05)
        for y in (0.1, 1.0, 1.9):
            m.box((0.14, 0.22, 0.7), (side * 1.14, y, 1.5), "HULL_DARK")


def truck() -> Model:
    """On the road with a crew in it. Its signature is a long bed behind a short cab with a lit window, and an arch with a lamp."""
    m = Model("truck", "vehicles", 2500)
    body(m, True)
    m.slab([(-1.12, 1.5), (-0.85, 1.5), (-0.7, 3.0), (0.7, 3.0), (0.85, 1.5), (1.12, 1.5), (0.9, 3.28), (-0.9, 3.28)], 0.35,
           (0, -0.35, 0), "HULL", along="y")
    m.box((0.5, 0.2, 0.14), (0, -0.4, 3.28), "LAMP")
    m.box((2.2, 0.2, 0.55), (0, 2.38, 1.5), "HULL")
    return m


def truck_empty() -> Model:
    """Parked, with nobody in it: dark, with its arch folded flat on the bed and its tail let down to the ground."""
    m = Model("truck_empty", "vehicles", 2500)
    body(m, False)
    m.slab([(-1.1, 0.0), (-0.8, 0.0), (-0.65, 1.5), (0.65, 1.5), (0.8, 0.0), (1.1, 0.0), (0.9, 1.8), (-0.9, 1.8)], 0.2,
           (0, 0.1, 2.18), "HULL", along="z")
    m.slab([(2.35, 1.45), (2.35, 1.65), (3.6, 0.15), (3.6, 0.0)], 1.9, (0, 0, 0), "HULL")
    return m


def truck_broken() -> Model:
    """Wrecked: the bed is torn off at an angle, a wheel lies beside it, and the lights are out."""
    m = Model("truck_broken", "vehicles", 2500)
    body(m, False)
    m.break_off((0, 0.9, 0.9), (0.45, 1, 0.15))
    m.drum(0.62, 0.45, (1.9, 1.5, 0.0), "ASH_DARK", sides=8)
    m.box((1.7, 1.2, 0.35), (-0.4, 2.3, 0.0), "HULL_DARK", turn=28, shift=(0.2, 0.1))
    m.box((0.35, 1.5, 0.35), (1.0, 2.4, 0.0), "HULL", turn=-40)
    m.rubble([(-1.7, 1.2, 0.7)], "PAINT")
    return m


MODELS = [truck, truck_empty, truck_broken]
