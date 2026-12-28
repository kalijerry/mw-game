"""Look samples of the ironclad's guns: the main turret on its barbette and a shielded secondary gun.

One block is about a metre. Both face north. These are samples only (no `BLOCKS`), so the default pack
leaves them out."""
import math
import random

from pack_rig_kit import box, drum, group, ladder, puffs, rig


def tile(paint, kind="riv", way="h", half="a", hurt=None):
    return f"nv_{paint}_{kind}_{way}_{half}" + (f"_{hurt}" if hurt else "")


def rivet(x, y, z, face, tex="steel"):
    """A rivet head standing proud of the face that looks towards `face`."""
    lo, hi = [x - .8, y - .8, z - .8], [x + .8, y + .8, z + .8]
    axis, way = "xyz".index(face[1]), 1 if face[0] == "+" else -1
    base = (x, y, z)[axis]
    lo[axis], hi[axis] = sorted((base, base + .8 * way))
    return box(*lo, *hi, tex)


def wall(x0, x1, y0, rows, z, deep, paint, kind="riv", way="h", turn=None, hurt=()):
    """A wall of plates in the x-y plane, butt joints staggered row by row. `hurt` maps (column, row) to damage."""
    out, hurt = [], dict(hurt)
    cols = max(1, math.ceil((x1 - x0) / 16 - .01))
    wide = (x1 - x0) / cols
    for row in range(rows):
        for col in range(cols):
            half = "ab"[(col + row) % 2]
            out.append(box(x0 + col * wide, y0 + row * 16, z, x0 + (col + 1) * wide, y0 + (row + 1) * 16, z + deep,
                           tile(paint, kind, way, half, hurt.get((col, row))), turn=turn))
    return out


def barrel(x, y, z, length, size=1.0, bore=True):
    """A built-up gun barrel running north from `z`: three steps, bands and a swelled muzzle."""
    a, b, c = length * .36, length * .7, length
    r = lambda v: v * size
    out = [drum("z", (x, y, 0), r(11), (z - a, z), "graphite", sides=16), drum("z", (x, y, 0), r(9), (z - b, z - a), "cast", sides=16),
           drum("z", (x, y, 0), r(7.6), (z - c, z - b), "cast", sides=16),
           *[drum("z", (x, y, 0), r(w), (z - at - 3, z - at), "steel", sides=16) for at, w in ((4, 12.2), (a, 11.8), (b, 9.8))],
           drum("z", (x, y, 0), r(9.2), (z - c - 7, z - c), "steel", hollow=r(4.6) if bore else 0, sides=16)]
    if bore:
        out.append(drum("z", (x, y, 0), r(4.6), (z - c - 2, z - c), "soot", sides=12))
    return out


W, D = 192, 272  # footprint of the main turret: 12 x 17 blocks, barrels out in front
CX, CZ = 96, 180  # middle of the barbette
DECK, ROOF = 40, 88


def barbette():
    out = [drum("y", (CX, 0, CZ), 80, (0, 34), tile("turret", "riv", "v", "b"), "graphite", sides=28),
           drum("y", (CX, 0, CZ), 84, (30, 36), "steel", "graphite", sides=28), drum("y", (CX, 0, CZ), 83, (0, 5), "graphite", sides=28),
           drum("y", (CX, 0, CZ), 68, (36, DECK), "graphite", sides=24)]
    for n in range(56):
        a = math.tau * (n + .5) / 56
        for y in (9, 26):
            out.append(box(-1, y - 1, -1, 1, y + 1, 1, "bright") | {"box": [CX + 80 * math.cos(a) - 1, y - 1, CZ + 80 * math.sin(a) - 1,
                                                                           CX + 80 * math.cos(a) + 1, y + 1, CZ + 80 * math.sin(a) + 1]})
    return out


def house(hurt=False):
    """The turning armoured house: sloped face, chamfered corners, thick roof."""
    x0, x1, z0, z1 = 24, 168, 116, 252
    cut = 34  # how far the corners are cut back
    h = {(2, 0): "crack", (3, 0): "dent", (1, 1): "pop", (6, 1): "scorch", (5, 0): "scorch"} if hurt else {}
    out = []
    # sides
    for x, face in ((x0, "-x"), (x1 - 8, "+x")):
        out += [s for row in range(3) for k in range(4)
                for s in [box(x, DECK + row * 16, z0 + cut + k * 17, x + 8, DECK + row * 16 + 16, z0 + cut + (k + 1) * 17,
                              tile("turret", half="ab"[(k + row) % 2], hurt="dent" if hurt and face == "-x" and (k, row) == (2, 1) else None))]]
        edge = x0 if face == "-x" else x1
        out += [rivet(edge, DECK + y, z0 + cut + 3 + k * 6, face, "bright") for y in (4, 44) for k in range(11)]
    # back, and the sloped face in front
    out += wall(x0 + cut, x1 - cut, DECK, 3, z1 - 8, 8, "turret")
    lean = ("x", 16, (CX, DECK, z0))
    out += wall(x0 + cut - 4, x1 - cut + 4, DECK, 3, z0, 9, "turret", turn=lean, hurt={k: v for k, v in h.items() if k[0] < 5})
    # chamfers
    long = cut * math.sqrt(2) + 2
    for px, pz, deg in ((x0, z0 + cut, 45), (x1, z0 + cut, 135), (x0, z1 - cut, -45), (x1, z1 - cut, -135)):
        t = ("y", deg, (px, 0, pz))
        side = 0 if -90 < deg < 90 else -8
        inward = 0 if deg in (45, -135) else -8
        for row in range(3):
            for k in range(3):
                bad = "scorch" if hurt and deg == 45 and k < 2 else None
                out.append(box(px + k * long / 3, DECK + row * 16, pz + inward, px + (k + 1) * long / 3, DECK + row * 16 + 16,
                               pz + inward + 8, tile("turret", half="ab"[(k + row) % 2], hurt=bad), turn=t))
    # roof: an octagon built from three slabs and four corner pieces
    def slab(a, b, c, d):
        return [box(a + i * 16, ROOF, b + j * 16, min(c, a + (i + 1) * 16), ROOF + 6, min(d, b + (j + 1) * 16),
                    tile("turret", "riv", "v", "ab"[(i + j) % 2], "scorch" if hurt and i + j < 2 else None))
                for i in range(math.ceil((c - a) / 16)) for j in range(math.ceil((d - b) / 16))]
    out += slab(x0 + cut, z0 + 14, x1 - cut, z1) + slab(x0, z0 + cut, x0 + cut, z1 - cut) + slab(x1 - cut, z0 + cut, x1, z1 - cut)
    for px, pz, deg in ((x0, z0 + cut, 45), (x1, z0 + cut, 135), (x0, z1 - cut, -45), (x1, z1 - cut, -135)):
        inward = 0 if deg in (45, -135) else -24
        out += [box(px + 4 + k * 14, ROOF, pz + inward, px + 4 + (k + 1) * 14, ROOF + 5.6, pz + inward + 24, tile("turret", "riv", "v", "ab"[k % 2]),
                    turn=("y", deg, (px, 0, pz))) for k in range(3)]
    out += [rivet(x, ROOF + 6, z, "+y", "bright") for x in range(x0 + 6, x1, 11) for z in (z0 + 40, z1 - 36)]
    out += [drum("y", (CX, 0, CZ), 46, (DECK - 4, DECK + 1), "graphite", sides=24)]
    return out


def fittings(hurt=False):
    out = []
    # sighting hoods with their slits
    for x in (50, 142):
        out += [drum("y", (x, 0, 150), 13, (ROOF + 6, ROOF + 18), "cast_rivet", "cast", sides=10), box(x - 8, ROOF + 10, 136.6, x + 8, ROOF + 14, 139, "soot"),
                drum("y", (x, 0, 150), 15, (ROOF + 17, ROOF + 20), "steel", sides=10)]
    # commander's hatch, open a little, and a mushroom vent
    out += [drum("y", (CX, 0, 214), 16, (ROOF + 6, ROOF + 11), "steel", "graphite", hollow=11, sides=16),
            drum("y", (CX, 0, 214), 11, (ROOF + 6, ROOF + 8), "soot", sides=16),
            drum("y", (CX + 22, 0, 214), 15, (ROOF + 10, ROOF + 13), "cast_rivet", "graphite", sides=16, turn=("z", -28, (CX + 12, ROOF + 10, 214))),
            drum("y", (60, 0, 230), 5, (ROOF + 6, ROOF + 14), "cast", sides=10), drum("y", (60, 0, 230), 9, (ROOF + 14, ROOF + 18), "cast", "steel", sides=10)]
    # rangefinder across the back of the roof
    out += [drum("x", (0, ROOF + 18, 188), 6.5, (6, 186), "gray", "graphite", sides=12), box(84, ROOF + 6, 182, 108, ROOF + 14, 194, "cast_rivet")]
    for x in (4, 176):
        out += [box(x, ROOF + 10, 180, x + 12, ROOF + 26, 196, "gray"), box(x + 2, ROOF + 14, 178.6, x + 10, ROOF + 22, 180, "cyan")]
    out += ladder(150, 252, 0, ROOF + 6, wide=13)
    for x in (30, 66, 98, 130, 160):
        out.append(box(x, ROOF + 6, 246, x + 1.6, ROOF + 22, 247.6, "brass"))
    out += [box(30, ROOF + 14, 246, 161.6, ROOF + 15.4, 247.6, "brass"), box(30, ROOF + 21, 246, 161.6, ROOF + 22.4, 247.6, "brass")]
    return out


def guns(hurt=False):
    """Twin guns in their canvas-collared mantlets; a hit leaves the west barrel broken and drooping."""
    y, z = DECK + 25, 122
    out = []
    for x in (CX - 28, CX + 28):
        out += [box(x - 18, y - 17, z - 8, x + 18, y + 17, z + 6, "cast_rivet"), drum("z", (x, y, 0), 15, (z - 17, z - 8), "canvas", sides=14),
                drum("z", (x, y, 0), 13.5, (z - 25, z - 17), "canvas", sides=14), drum("z", (x, y, 0), 14.4, (z - 19, z - 16), "brass", sides=14)]
        out += [rivet(x + dx, y + dy, z - 8, "-z", "bright") for dx in (-15, -5, 5, 15) for dy in (-14, 14)]
        if hurt and x > CX:
            droop = ("x", -9, (x, y, z - 20))
            out += [{**s, "turn": {"axis": "x", "deg": -9, "pivot": [x, y, z - 20]}} for s in barrel(x, y, z - 22, 66, bore=False)[:5]]
            for k, deg in enumerate((0, 70, 140, 215, 290)):
                a = math.radians(deg)
                out.append(box(x + 7 * math.cos(a) - 2, y + 7 * math.sin(a) - 2, z - 22 - 66 - 9 - 3 * (k % 3), x + 7 * math.cos(a) + 2,
                               y + 7 * math.sin(a) + 2, z - 22 - 62, "bright" if k % 2 else "graphite", turn=droop))
            out.append(drum("z", (x, y, 0), 6, (z - 22 - 68, z - 22 - 65), "soot", sides=10, turn=droop))
        else:
            out += barrel(x, y, z - 22, 100)
    return out


def scars():
    """What a heavy shell leaves: a gouge through the sloped face, torn flaps and loose plate on the barbette."""
    rnd = random.Random(4)
    # through the near side wall, where the plates are peeled out
    out = [box(166, 50, 164, 169.5, 78, 196, "nv_inside")]
    for y, z, deg, axis, wide, tall in ((64, 163, -44, "y", 16, 26), (62, 197, 40, "y", 16, 22), (80, 180, -36, "z", 28, 12), (49, 178, 34, "z", 24, 10)):
        out.append(box(168, y - tall / 2, z - wide / 2, 171, y + tall / 2, z + wide / 2, tile("turret", half="b", hurt="crack"), turn=(axis, deg, (168, y, z))))
    out += [box(168, 56 + 8 * k, 166 + 5 * k, 171, 59 + 8 * k, 192 - 3 * k, "bright", turn=("x", 26 - 33 * k, (170, 63, 180))) for k in range(3)]
    out += [box(166.5, 50, 168, 170, 53, 192, "ember", glow=True)]
    out += [box(x, 0, z, x + 2.4, 2, z + 2.4, "bright") for x, z in ((rnd.uniform(182, 191), rnd.uniform(150, 220)) for _ in range(20))]
    out += [box(40, 2, 90, 72, 6, 108, tile("turret", half="a", hurt="pop"), turn=("y", 27, (56, 3, 99))),
            box(150, 1, 92, 166, 5, 112, tile("turret", half="b", hurt="dent"), turn=("y", -41, (158, 3, 102)))]
    out += [box(x, 0, z, x + 2.4, 2, z + 2.4, "bright") for x, z in ((rnd.uniform(10, 180), rnd.uniform(84, 108)) for _ in range(34))]
    return out


def turret(hurt=False):
    solids = barbette() + house(hurt) + fittings(hurt) + guns(hurt) + (scars() if hurt else [])
    smoke = puffs((170, 78, 188), 90, 10, 6, 6, tex="smoke", drift=(20, 40), when=("run",)) if hurt else []
    return rig((W // 16, 8, D // 16), group(solids), smoke)


def secondary(hurt=False):
    """A quick-firing gun behind a curved shield on a pedestal."""
    out = [drum("y", (32, 0, 72), 26, (0, 6), "cast_rivet", "graphite", sides=16), drum("y", (32, 0, 72), 13, (6, 22), "cast", sides=14),
           box(22, 22, 58, 42, 38, 92, "nv_turret_riv_h_b"), drum("x", (0, 30, 72), 6, (18, 46), "steel", "brass", sides=10)]
    for px, deg, a in ((12, 24, "a"), (32, 0, "b"), (52, -24, "a")):
        mid = 52 + (0 if deg == 0 else 4)
        out.append(box(px - 10.5, 14, mid, px + 10.5, 52, mid + 4, tile("turret", half=a, hurt="dent" if hurt and deg else None), turn=("y", deg, (px, 0, mid + 2))))
        out += [rivet(px + dx, y, mid, "-z", "bright") for dx in (-7, 0, 7) for y in (18, 48)] if deg == 0 else []
    out += [box(10, 50, 54, 54, 53, 70, "nv_turret_weld_h_b"), box(28, 34, 50, 36, 42, 52.5, "soot")]
    out += barrel(32, 30, 58, 62, size=.52)
    out += [drum("x", (0, 30, 92), 8, (44, 48), "brass", hollow=6, sides=12), box(30.8, 30, 84.8, 33.2, 31, 99, "brass"),
            box(14, 30, 80, 18, 48, 84, "steel"), box(12, 46, 78, 20, 52, 86, "brass")]
    return rig((4, 4, 7), group(out))


RIGS = {"naval_turret": turret, "naval_turret_hit": lambda: turret(True), "naval_secondary": secondary,
        "naval_secondary_hit": lambda: secondary(True)}
