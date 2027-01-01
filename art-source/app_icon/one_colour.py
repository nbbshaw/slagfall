"""The one-colour versions of the app icons, drawn over the full ones.

Android tints them to match the phone's theme. Each icon is a list of
(shape, strength) on a canvas of 108 by 108, the same frame as the full icon.
Shapes may run past the frame, because phones cut their own outline.
"""
import random

from shapely import affinity
from shapely.geometry import LineString, MultiPoint, Point, Polygon
from shapely.ops import unary_union, voronoi_diagram

FULL, MID, SOFT = 1.0, 0.6, 0.3


def poly(*points):
    return Polygon(points)


def line(width, *points):
    return LineString(points).buffer(width / 2, cap_style="flat", join_style="mitre")


def crust(shape, gap, seeds, seed=1, edge=None):
    """Plates of cooled crust: what is left of a shape between the molten cracks."""
    if isinstance(seeds, int):
        r, points = random.Random(seed), []
        x0, y0, x1, y1 = shape.bounds
        apart = (shape.area / seeds) ** 0.5 * 0.8
        for _ in range(4000):
            p = Point(r.uniform(x0, x1), r.uniform(y0, y1))
            if shape.contains(p) and all(p.distance(q) > apart for q in points):
                points.append(p)
        seeds = points
    inner = shape.buffer(-(gap if edge is None else edge))
    cells = [c.intersection(inner).buffer(-gap / 2) for c in voronoi_diagram(MultiPoint(seeds), envelope=shape.buffer(30)).geoms]
    return unary_union([c.buffer(-0.5).buffer(0.5, join_style="mitre") for c in cells])


def rock(x, y, r, seed=1):
    """An uneven lump of slag."""
    rnd = random.Random(seed)
    return MultiPoint([Point(x, y).buffer(r * rnd.uniform(0.9, 1.06)).exterior.interpolate((k + rnd.uniform(-0.3, 0.3)) / 11, True) for k in range(11)]).convex_hull


def trail(x, y, r, dx, dy, length, taper=0.0):
    """The glowing tail behind a falling lump."""
    n = (dx * dx + dy * dy) ** 0.5
    dx, dy = dx / n, dy / n
    far = r * taper
    tip = (x + dx * length, y + dy * length)
    return unary_union([Point(x, y).buffer(r), poly((x - dy * r, y + dx * r), (x + dy * r, y - dx * r), (tip[0] + dy * far, tip[1] - dx * far), (tip[0] - dy * far, tip[1] + dx * far))])


def comet(x, y, r, dx, dy, length, seed=1, cells=0, gap=1.5):
    """A lump with its tail, as one pair of layers."""
    lump = rock(x, y, r, seed)
    tail = trail(x, y, r * 0.95, dx, dy, length).difference(lump.buffer(gap))
    return [(lump.difference(crust(lump, r * 0.22, cells, seed)) if cells else lump, FULL), (tail, MID)]


def moon():
    ball = Point(61, 46).buffer(35.5, 64)
    cracks = unary_union([
        line(2.4, (47, 11), (58.5, 18.5), (56.6, 24)), line(3.2, (56.8, 21), (55.5, 36), (54.5, 50)), line(3, (55.5, 48), (40, 64)),
        line(2, (31, 23), (38, 30), (46, 25.5), (57, 22.5)), line(1.8, (58, 18.5), (68, 17), (75.5, 19), (88, 19.5)),
        line(1.6, (75.5, 18.5), (84, 33), (87, 45), (87, 58)), line(1.8, (99, 52), (87, 58), (82, 62), (70, 72)), line(1.6, (56.5, 29), (82.5, 62.5)),
        poly((51, 50), (55.5, 47), (74, 69), (71, 84), (66, 75)),
    ])
    bite = poly((10, 40), (24, 43), (32, 49), (34, 54), (43, 55), (41, 63), (47, 71), (54, 75.5), (66, 75), (72, 90), (10, 110))
    spill = poly((16, 55), (23.5, 46), (30.5, 50), (33, 56.5), (40.5, 57.5), (38.5, 64), (45, 73), (53, 78), (64, 77.5), (68, 80.5), (60, 82), (57, 85), (51, 85.5), (49.5, 92), (46, 86), (37, 84), (31, 90), (17, 87), (22, 79), (16, 78), (21, 71), (16, 69), (21, 64))
    shards = [poly((24, 69), (34, 69), (36, 75), (28, 83), (23, 76)), poly((38, 78), (47, 80), (50, 88), (40, 88), (33, 82)), poly((54, 88), (64, 84), (62, 93), (50, 94)), poly((22, 52), (28, 53), (30, 61), (24, 62))]
    plates = unary_union(shards)
    parts = [(ball.difference(cracks).difference(bite), FULL), (spill.difference(plates.buffer(1.3)), MID), (plates, FULL)]
    for x, y, r, dx, dy, n in ((8, 65.5, 3.4, 1, -0.45, 13), (17, 93, 5.4, 0.8, -1, 13), (42, 99, 3.8, 0.35, -1, 11)):
        lump = rock(x, y, r, 3)
        tail = trail(x, y, r * 0.9, dx, dy, n, 0.5).difference(lump.buffer(1.1)).difference(unary_union([spill, plates]).buffer(1.1))
        parts += [(lump, FULL), (tail, MID)]
    return parts


def first_slag():
    lump = poly((13.5, 74), (17, 66), (22, 60), (32, 51), (45, 51), (56, 59), (58.5, 71), (54, 86), (45, 96), (37, 98.5), (25, 93), (17, 83))
    wide = poly((22, 47), (68, 2), (100, -36), (150, -20), (110, 8), (70, 80), (56, 85), (30, 60))
    core = poly((31, 46), (82, 2), (110, -30), (130, -30), (98, 12), (66, 72), (50, 70))
    clear = lump.buffer(2)
    plates = crust(lump, 4.6, [(31, 65), (47, 63), (30, 83), (48, 81), (40, 95), (15, 73), (58, 72)], edge=2.8)
    parts = [(lump.difference(plates), FULL), (plates, SOFT), (wide.difference(core.buffer(0)).difference(clear), SOFT), (core.difference(clear), MID)]
    for args in ((14, 39, 4.6, 0.72, -0.9, 27, 2), (76, 85, 5.4, 0.66, -0.9, 25, 5), (95, 62, 3.2, 0.66, -0.9, 16, 7)):
        parts += comet(*args)
    return parts


def hold_the_dome():
    shell = affinity.scale(Point(53.5, 87).buffer(42, 64), 1, 1).intersection(poly((0, 0), (108, 0), (108, 87), (0, 87))).union(affinity.scale(Point(53.5, 87).buffer(42, 64), 1, 0.14))
    lump = poly((57, 40), (57, 31), (64, 26), (72, 24.5), (80, 28), (83.5, 37), (80, 46), (74, 51.5), (64, 49.5))
    roof = poly((42, 53), (65.5, 53), (68.5, 65.5), (38.5, 65.5))
    body = poly((40.5, 67.5), (67, 67.5), (67, 88.5), (40.5, 88.5))
    ribs = unary_union([line(1.3, (46, 52), (43.6, 66)), line(1.3, (53.7, 52), (53.5, 66)), line(1.3, (61.5, 52), (63.5, 66))])
    window = unary_union([poly((54, 71), (57.6, 71), (57.6, 79), (54, 79)), poly((59.2, 71), (62.8, 71), (62.8, 79), (59.2, 79))])
    door = poly((44, 72), (50, 72), (50, 88.5), (44, 88.5))
    house = unary_union([roof.difference(ribs), body.difference(window)])
    away = lump.buffer(2.2)
    rim = shell.difference(shell.buffer(-3.2)).difference(away)
    cells = unary_union([line(1.3, (13, 75), (24, 72), (31, 58), (29, 52)), line(1.3, (24, 72), (30, 82), (27, 94)), line(1.3, (30, 82), (40, 80)), line(1.3, (31, 58), (41, 55)), line(1.3, (94, 75), (83, 71), (77, 60), (80, 54)), line(1.3, (83, 71), (77, 82), (80, 94)), line(1.3, (77, 82), (67, 80)), line(1.3, (77, 60), (68, 58))]).intersection(shell)
    hole = house.buffer(1.8).union(unary_union([roof, body]).buffer(1.8))
    glass = shell.buffer(-3.2).difference(hole).difference(away)
    wide = poly((60.5, 30), (62, 20), (72, -2), (86, -40), (150, -40), (106, 2), (86, 41), (78, 44))
    core = poly((67, 26), (80, 0), (96, -40), (136, -40), (100, 0), (82, 36))
    sparks = unary_union([poly((49.5, 27), (53, 30.5), (51.5, 31.5)), poly((44, 33), (47.5, 33.6), (46, 35)), poly((51, 42), (55, 42.6), (54, 44.5)), poly((87, 47), (83, 47), (84, 49))])
    plates = crust(lump, 3, [(63, 32), (74, 31), (67, 43), (77, 42)], edge=2)
    return [(house.difference(door), FULL), (door, MID), (rim, FULL), (glass.difference(cells), SOFT), (cells.intersection(glass), MID), (lump.difference(plates), FULL), (plates, SOFT), (wide.difference(core).difference(away), SOFT), (core.difference(away), MID), (sparks, FULL)]


def in_the_visor():
    cap = poly((25, 18.8), (38, 8.5), (54, 4), (69, 7.5), (81, 17), (81.5, 18.8))
    band = poly((22, 20.6), (82.5, 20.6), (83.5, 26.4), (20.5, 26.4)).difference(unary_union([line(1, (x, 20), (x - 0.4, 27)) for x in (32, 43, 54, 65, 75)]))
    frame = poly((20, 28.2), (82, 28.2), (82.5, 45), (77, 63.5), (23.5, 63.5), (16.5, 45))
    glass = frame.buffer(-2.6, join_style="mitre")
    side = poly((84.5, 21), (89, 31), (88, 45), (79.5, 64), (84.6, 45.5), (84.4, 27))
    streaks = unary_union([trail(36.5, 53, 5, 0.47, -0.88, 32), trail(59.5, 43, 3.6, 0.6, -0.84, 19), trail(23.8, 40.5, 2, 0.5, -0.86, 11.5)]).intersection(glass)
    base = Point(64, 61).buffer(11.5, 32).intersection(glass)
    little = base.difference(Point(64, 61).buffer(8.9, 32)).union(poly((60, 61), (60, 58), (62.5, 55.5), (66.5, 55.5), (69, 58), (69, 61)).intersection(glass))
    collar = poly((20, 67), (86, 67), (85, 79), (17, 79)).difference(unary_union([line(1, (x, 66), (x + k, 80)) for x, k in ((31, -1), (43, -0.5), (55, 0), (67, 0.5), (77, 0.8))]))
    suit = poly((20, 81), (86, 81), (88, 92), (87, 150), (20, 150), (21, 92))
    box = poly((39, 89), (61, 89), (61, 103), (39, 103))
    arms = unary_union([poly((-20, 70), (15, 63), (17.5, 66), (14.5, 80), (18.5, 82), (19, 92), (18, 150), (-20, 150)), poly((88, 69), (93, 64), (130, 72), (130, 150), (89, 150), (90, 92), (87.5, 80))])
    ears = unary_union([poly((11.5, 34), (17, 34), (14.6, 45), (15.2, 48.5), (11.5, 48.5)), poly((91, 34), (97, 34), (96, 53), (87.5, 53), (90.4, 45))])
    return [(unary_union([cap, band, frame.difference(glass), side, collar, ears, box]), FULL), (streaks.difference(base.buffer(1.2)).union(little), FULL), (glass.difference(streaks.buffer(0.9)).difference(base.buffer(1)), SOFT), (suit.difference(box.buffer(1.6)).union(arms), MID)]


def last_watch():
    top = poly((57.5, 52), (64, 48), (81, 48), (88, 52))
    mast = poly((71.8, 34), (73.4, 34), (74, 48), (71.2, 48))
    cabin = poly((56.5, 53.5), (88.5, 53.5), (85.6, 63.5), (59.8, 63.5))
    panes = unary_union([poly((59, 55.3), (62.3, 55.3), (64, 61.8), (61.2, 61.8)), poly((64.3, 55.3), (71.8, 55.3), (71.8, 61.8), (66, 61.8)), poly((73.6, 55.3), (80.8, 55.3), (79.3, 61.8), (73.6, 61.8)), poly((82.8, 55.3), (86.3, 55.3), (84.2, 61.8), (81.3, 61.8))])
    under = poly((59.5, 65.2), (86, 65.2), (80.5, 71), (65, 71))
    shaft = poly((65, 72.7), (80.8, 72.7), (83, 95), (88.5, 98.5), (88.5, 104), (62.5, 104), (62.5, 88), (64, 86))
    lit = poly((65, 72.7), (70, 72.7), (70, 104), (62.5, 104), (62.5, 88), (64, 86))
    roof = poly((20, 74.5), (62.6, 74.5), (60.5, 86.5), (6.5, 86.5))
    ribs = unary_union([line(1.3, (28 + 9 * k, 73), (14.5 + 9.3 * k, 88)) for k in range(5)])
    hut = poly((9, 88.3), (60.5, 88.3), (60.5, 104), (9, 104))
    door = unary_union([poly((23.5, 91), (29.2, 91), (29.2, 104), (23.5, 104)), poly((30.8, 91), (36.5, 91), (36.5, 104), (30.8, 104))])
    wall = hut.difference(door.buffer(1.5, join_style="mitre"))
    posts = unary_union([line(1.8, (x, 88.3), (x, 104)) for x in (10, 19.5, 40, 53)])
    ground = poly((-30, 105.8), (140, 105.8), (140, 150), (-30, 150))
    parts = [(unary_union([top, mast, cabin.difference(panes), under, roof.difference(ribs), posts, ground, shaft.difference(lit)]), FULL), (panes, SOFT), (lit, MID), (wall.difference(posts.buffer(0.01)), MID), (door, FULL)]
    lump = rock(25, 33.5, 8.2, 4)
    parts += [(lump.difference(crust(lump, 1.9, 5, 3)), FULL), (trail(25, 33.5, 7.6, 0.5, -0.87, 70, 0.8).difference(lump.buffer(1.6)), MID)]
    far = rock(92.5, 35, 4.6, 6)
    parts += [(far, FULL), (trail(92.5, 35, 4.3, 0.5, -0.87, 60, 0.6).difference(far.buffer(1.4)), MID)]
    return parts + comet(11, 64, 3.4, 0.5, -0.87, 22, 8)


def cast_plate():
    half = [(-2.1, 3.2), (2.3, 3.2), (3.2, 2.3), (3.2, 1.3), (1.6, 1.3), (1.6, 1.75), (1.35, 2.0), (-1.15, 2.0), (-1.55, 1.6), (-1.55, 1.1), (-1.15, 0.72), (2.2, 0.72), (3.2, -0.28), (3.2, -2.2), (2.2, -3.2), (-2.3, -3.2), (-3.2, -2.3), (-3.2, -1.3), (-1.6, -1.3), (-1.6, -1.75), (-1.35, -2.0), (1.15, -2.0), (1.55, -1.6), (1.55, -1.0), (1.15, -0.62), (-2.2, -0.62), (-3.2, 0.38), (-3.2, 2.1)]
    letter = Polygon([(54 + x * 11.6, 54 - y * 11.6) for x, y in half])
    bolts = unary_union([Point(x, y).buffer(4.6, 2).buffer(0) for x in (12, 96) for y in (12, 96)])
    plate = poly((-40, -40), (150, -40), (150, 150), (-40, 150)).difference(letter.buffer(2.2, join_style="mitre")).difference(bolts.buffer(1.6))
    plates = crust(letter, 2.3, 24, 5, edge=2.3)
    return [(letter.difference(plates), FULL), (plates, SOFT), (bolts, FULL), (plate, SOFT)]


ICONS = {"dome": hold_the_dome, "fall": first_slag, "visor": in_the_visor, "moon": moon, "roof": last_watch, "plate": cast_plate}


def path(shape):
    """A shape as SVG path data."""
    out = []
    for p in getattr(shape, "geoms", [shape]):
        if p.geom_type == "Polygon" and p.area > 0.15:
            for ring in [p.exterior, *p.interiors]:
                out.append("M" + "L".join(f"{x:.1f} {y:.1f}" for x, y in list(ring.simplify(0.04).coords)[:-1]) + "Z")
    return "".join(out)


def svg(name, frame="0 0 108 108", attributes=""):
    """One icon as SVG, in the colour of the text around it."""
    body = "".join(f'<path fill="currentColor" fill-rule="evenodd"{"" if s == FULL else f" opacity=\"{s}\""} d="{path(p)}"></path>' for p, s in ICONS[name]() if not p.is_empty)
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{frame}"{attributes}>{body}</svg>'
