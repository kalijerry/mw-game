"""Gear train demo: gears, shafts, the corner box and a water wheel. Every axle runs along z; the game tilts it.

Pitch radius 7.6 with 8 teeth and 15.1 with 16: straight neighbours and diagonal pairs both mesh."""
from pack_rig_kit import box, drum, group, rig, spin, wheel

C = (8, 8, 0)
TURN = spin("z", C, 1)


def cog(radius_root, radius_tip, teeth, spokes, z0=6, z1=10):
    """A brass cog with an open web: rim, spokes, iron hub and square-cut teeth."""
    rim = radius_root - 2.4
    out = [drum("z", C, radius_root, (z0, z1), "bronze", hollow=rim, sides=16 if teeth == 8 else 32),
           drum("z", C, 3.4, (z0 - .6, z1 + .6), "cast", "bronze", sides=10),
           drum("z", C, 1.9, (0, 16), "steel", sides=8), box(7.4, 9.6, z1 + .6, 8.6, 10.6, z1 + 1.2, "bright")]
    for n in range(spokes // 2):
        out.append(box(8 - rim - .4, 7, z0 + .8, 8 + rim + .4, 9, z1 - .8, "cast", turn=("z", n * 360 / spokes, C)))
    for n in range(teeth):
        out.append(box(8 + radius_root - .7, 6.6, z0 + .2, 8 + radius_tip, 9.4, z1 - .2, "bronze", turn=("z", n * 360 / teeth, C)))
    return out


def small():
    return rig((1, 1, 1), group(cog(6.4, 9.3, 8, 4), TURN))


def large():
    return rig((1, 1, 1), group(cog(13.8, 16.8, 16, 6), TURN))


def shaft():
    return rig((1, 1, 1), group([drum("z", C, 1.9, (0, 16), "steel", sides=10),
                                 drum("z", C, 2.9, (1.5, 3.5), "cast", sides=8), drum("z", C, 2.9, (12.5, 14.5), "cast", sides=8),
                                 box(7.3, 9.4, 4, 8.7, 10.4, 12, "bronze")], TURN))


def bevel(axis, pivot, at):
    """One bevel gear near the face `axis` points to: a stepped cone with teeth."""
    out = [drum(axis, at, 4.6, (10.6, 11.8), "bronze", sides=14), drum(axis, at, 3.4, (11.8, 13), "bronze", sides=12),
           drum(axis, at, 1.9, (12.4, 16), "steel", sides=8)]
    for n in range(8):
        if axis == "z":
            out.append(box(11.6, 7.1, 9.8, 13.8, 8.9, 11.4, "bronze", turn=("z", n * 45, pivot)))
        else:
            out.append(box(9.8, 11.6, 7.1, 11.4, 13.8, 8.9, "bronze", turn=("x", n * 45 + 22.5, pivot)))
    return out


def corner():
    bars = []
    for a in (1, 13.4):
        for b in (1, 13.4):
            bars += [box(a, 1, b, a + 1.6, 15, b + 1.6, "darkwood"), box(1, a, b, 15, a + 1.6, b + 1.6, "darkwood"),
                     box(a, b, 1, a + 1.6, b + 1.6, 15, "darkwood")]
    return rig((1, 1, 1), group(bars),
               group(bevel("z", (8, 8, 0), (8, 8, 0)), spin("z", (8, 8, 0), 1)),
               group(bevel("x", (0, 8, 8), (0, 8, 8)), spin("x", (0, 8, 8), -1)))


def waterwheel():
    """Two timber rims with eight paddles between them, on an axle through the block."""
    solids = [*wheel("z", C, 22, (3, 5), "darkwood", "timber", spokes=8, hub=4, thick=2.4),
              *wheel("z", C, 22, (11, 13), "darkwood", "timber", spokes=8, hub=4, thick=2.4),
              drum("z", C, 2.4, (0, 16), "steel", sides=10)]
    for n in range(12):
        solids.append(box(24, 7.2, 3.4, 33, 8.8, 12.6, "timber", turn=("z", n * 30, C)))
    return rig((1, 1, 1), group(solids, TURN))


RIGS = {"gt_small": small, "gt_large": large, "gt_shaft": shaft, "gt_corner": corner, "gt_wheel": waterwheel}
_SIDES = ["nx", "px", "ny", "py", "nz", "pz"]
BLOCKS = {**{f"gear_{k}_{a}": f"gt_{k}" for k in ("shaft", "small", "large") for a in "xyz"},
          **{f"gear_corner_{u}_{v}": "gt_corner" for i, u in enumerate(_SIDES) for v in _SIDES[i + 1:] if u[1] != v[1]},
          "water_wheel_wood": "gt_wheel"}
CELLS = None
