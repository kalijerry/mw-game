"""Rockets by the part, one block to the metre: tanks, bells, cones and whole vehicles, standing or lying down.

Every part is a list of `(length, radius, texture)` slices laid end to end, so the shop, the assembly tower and the
launch pad all show the same rocket."""
import math

from pack_rig_kit import box, drum

CARRIER, REUSED, SOUNDING = 24, 26, 9  # body radius of each kind


def ogive(length, r, tex, steps=7, tip="graphite"):
    """A nose that closes in smoothly to a small tip."""
    out = []
    for n in range(steps):
        t = (n + .5) / steps
        out.append((length / steps, max(1.5, r * math.sqrt(1 - t ** 1.7)), tip if n == steps - 1 else tex))
    return out


def bell(length, r):
    """An engine bell, wide end first."""
    return [(length * .2, r, "soot"), (length * .25, r * .88, "copper"), (length * .2, r * .7, "copper"), (length * .15, r * .48, "bright"), (length * .2, r * .6, "steel")]


def total(parts):
    return sum(p[0] for p in parts)


def stack(parts, axis, start, at, sides=20):
    """The slices as solids along `axis`, the first one starting at `start`."""
    out = []
    for long, r, tex in parts:
        out.append(drum(axis, at, r, (start, start + long), tex, sides=sides if r > 5 else 10))
        start += long
    return out


def bells(count, ring, length, r, axis, start, at):
    """`count` engines, one in the middle when there is an odd one out, the others on a circle of radius `ring`."""
    x, y, z = at
    spots = [(0, 0)] if count % 2 else []
    around = count - len(spots)
    spots += [(ring * math.cos(math.tau * (n + .5) / around), ring * math.sin(math.tau * (n + .5) / around)) for n in range(around)]
    out = []
    for a, b in spots:
        centre = (x + a, y, z + b) if axis == "y" else (x, y + a, z + b)
        out += stack(bell(length, r), axis, start, centre, sides=12)
    return out


def tank(r, long=96, tex="bright"):
    """One propellant tank: a ribbed barrel between two domes."""
    dome = [(3, r * .6, tex), (3, r * .85, tex)]
    ribs = [s for _ in range(4) for s in ((2, r + .6, "steel_rivet"), ((long - 20) / 4, r, tex))]
    return dome + ribs + [(2, r + .6, "steel_rivet")] + dome[::-1]


def lower(r=CARRIER):
    """First stage of the one-way carrier: 13 m of white tank with a dark skirt and a band."""
    return [(10, r + 1, "graphite"), (92, r, "white"), (6, r + .5, "red"), (86, r, "white"), (14, r, "graphite")]


def upper(r=CARRIER):
    """Second stage, up to the payload adapter."""
    return [(6, r - 1, "graphite"), (66, r, "white"), (4, r + .5, "red"), (8, r, "gray")]


def fairing(r=CARRIER + 3):
    return [(8, r - 2, "gray"), (54, r, "white"), (3, r + .4, "lamp_amber"), *ogive(42, r, "white")]


def carrier(axis, start, at):
    """The one-way carrier, 27 m from bell to nose."""
    out = bells(5, 14, 16, 7, axis, start, at)
    return out + stack(lower() + upper() + fairing(), axis, start + 14, at)


def sounding(axis, start, at):
    """The small sounding rocket: 12 m, one engine, four fins."""
    r = SOUNDING
    body = [(8, r + .6, "graphite"), (58, r, "lamp_amber"), (4, r + .4, "white"), (56, r, "lamp_amber"), (4, r + .4, "graphite"), (22, r, "white"), *ogive(28, r, "red")]
    out = bells(1, 0, 11, 6, axis, start, at) + stack(body, axis, start + 9, at, sides=14)
    x, y, z = at
    for n in range(3):
        w, a, b = r + 13 - 4 * n, start + 10 + 9 * n, start + 19 + 9 * n
        if axis == "y":
            out += [box(x - w, a, z - .8, x + w, b, z + .8, "white"), box(x - .8, a, z - w, x + .8, b, z + w, "white")]
        else:
            out += [box(a, y - w, z - .8, b, y + w, z + .8, "white"), box(a, y - .8, z - w, b, y + .8, z + w, "white")]
    return out


def booster(axis, start, at, used=False, legs=False):
    """The booster that flies back, 17 m: nine engines, four legs, four steering fins at the top."""
    r = REUSED
    x, y, z = at
    skin, foot = ("gray", "soot") if used else ("white", "graphite")
    parts = [(12, r + 1.5, "soot" if used else "graphite"), (70, r, foot), (6, r + .5, "cyan"), (124, r, skin), (18, r, "graphite")]
    out = bells(9, 17, 14, 6, axis, start, at) + stack(parts, axis, start + 12, at)
    top = start + 12 + total(parts)
    for n in range(4):
        ax, az = ((1, 0), (0, 1), (-1, 0), (0, -1))[n]
        px, pz = (az, ax)  # across the leg
        def slab(u0, v0, u1, v1, half, tex):
            """A slab `u` out from the middle, `v` along the body, `half` wide across."""
            lo = [min(ax * u0, ax * u1) - abs(px) * half, min(az * u0, az * u1) - abs(pz) * half]
            hi = [max(ax * u0, ax * u1) + abs(px) * half, max(az * u0, az * u1) + abs(pz) * half]
            if axis == "y":
                return box(x + lo[0], v0, z + lo[1], x + hi[0], v1, z + hi[1], tex)
            return box(v0, y + lo[0], z + lo[1], v1, y + hi[0], z + hi[1], tex)
        out.append(slab(r, top - 22, r + 13, top - 18, 7, "steel_rivet"))
        if legs:
            steps = 7
            out += [slab(r - 2 + 40 * k / steps, start + 44 - 46 * (k + 1) / steps, r - 2 + 40 * (k + 1) / steps, start + 50 - 46 * k / steps, 4, "graphite") for k in range(steps)]
            out.append(slab(r + 30, start - 2, r + 42, start + 1, 7, "steel"))
        else:
            out.append(slab(r, start + 16, r + 3, start + 74, 6, "graphite"))
    return out


def reusable(axis, start, at):
    """The rocket that is flown again: the booster with a short upper stage and a wide fairing, 28 m in all."""
    r = REUSED
    top = [(6, r - 2, "graphite"), (58, r, "white"), (4, r + .5, "cyan"), (6, r - 1, "gray"), (54, r + 2, "white"), (3, r + 2.4, "cyan"), *ogive(44, r + 2, "white", tip="cyan")]
    return booster(axis, start, at) + stack(top, axis, start + 12 + 230, at)
