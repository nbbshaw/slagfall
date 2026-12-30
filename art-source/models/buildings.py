"""Buildings that belong to the player's company."""

from kit import Model


def assembly_shop(lit: int = 1) -> Model:
    """A hall with a saw-tooth roof, two round tanks and one chimney. Makes motors and optics.

    `lit` says how many roof windows have light: 1 for a new building, 3 once people live there.
    """
    m = Model("assembly_shop", "buildings", 1200)
    m.base(11.6, 11.6, cut=1.4)
    # The hall. Its roof is what tells it apart from far away.
    m.box((6.6, 6.4, 3.0), (-1.9, 1.7, 0.3), "HULL", bevel=0.18)
    m.box((6.8, 6.6, 0.5), (-1.9, 1.7, 0.9), "RUST")
    for step in range(3):
        y = -0.35 + step * 2.05
        m.slab([(y - 1.0, 3.2), (y + 1.0, 3.2), (y + 1.0, 3.5), (y - 0.75, 5.0), (y - 1.0, 5.0)], 6.2, (-1.9, 0, 0), "HULL", top="HULL_DARK")
        m.box((6.2, 0.25, 0.12), (-1.9, y - 0.88, 5.0), "HULL_LIGHT")
        m.box((5.2, 0.12, 0.6), (-1.9, y - 1.02, 4.0), "LAMP" if step < lit else "ASH_DARK")
    # Where goods come in: a wide door under a hood.
    m.box((3.0, 1.6, 2.2), (-1.9, -2.1, 0.3), "HULL", bevel=0.15)
    m.box((2.0, 0.2, 1.3), (-1.9, -2.85, 0.35), "ASH_DARK")
    m.box((2.0, 0.24, 0.22), (-1.9, -2.86, 1.75), "HULL_LIGHT")
    # Tanks.
    for y, radius, height in ((-3.0, 1.75, 2.9), (1.0, 1.75, 3.7)):
        middle, band = height * 0.5, radius + 0.12
        m.lathe([(radius, 0.3), (radius, middle), (band, middle), (band, middle + 0.4), (radius, middle + 0.4),
                 (radius, height), (radius * 0.55, height + 0.55), (0, height + 0.7)],
                (3.6, y, 0), ["HULL", "RUST", "RUST", "RUST", "HULL", "HULL_DARK", "HULL_DARK"], sides=14)
    # The chimney, with a dark mouth.
    m.lathe([(1.15, 0.3), (0.85, 1.6), (0.62, 7.0), (0.8, 7.0), (0.8, 7.7), (0.5, 7.7), (0.5, 7.2), (0, 7.2)], (3.5, 4.3, 0),
            ["HULL_DARK", "HULL", "RUST", "RUST", "HULL_LIGHT", "ASH_DARK", "ASH_DARK"], sides=10)
    # Pipes from the hall to the tanks and on to the chimney.
    m.tube([(1.2, -0.2, 2.3), (2.4, -0.2, 2.3), (2.4, -1.6, 2.3), (3.0, -2.2, 2.3)], 0.24, "HULL_DARK")
    m.tube([(1.2, 3.6, 2.6), (2.2, 3.6, 2.6), (2.8, 4.1, 2.6)], 0.32, "HULL_DARK")
    m.tube([(3.6, -3.0, 3.2), (3.6, -3.0, 4.6), (3.6, 1.0, 4.6), (3.6, 1.0, 4.0)], 0.2, "HULL")
    # Crates.
    m.box((1.2, 1.2, 0.9), (-4.6, -3.9, 0.3), "HULL", top="RUST", turn=12)
    m.box((0.9, 0.9, 0.7), (-3.3, -4.6, 0.3), "HULL", turn=-18)
    return m


def assembly_shop_broken() -> Model:
    """The same building after a hit: the roof is torn off and the chimney has snapped."""
    m = assembly_shop(lit=0)
    m.name = "assembly_shop_broken"
    m.break_off((0, 0, 2.9), (0.35, -0.25, 1))
    m.rubble([(-4.3, -4.0, 1.5), (0.6, -4.2, 1.2), (4.2, -0.9, 1.4)], "HULL_DARK", z=0.3)
    m.tube([(0.9, -5.0, 0.7), (4.6, -4.4, 0.8)], 0.55, "RUST", sides=8, caps=True)
    return m


MODELS = [assembly_shop, assembly_shop_broken]
