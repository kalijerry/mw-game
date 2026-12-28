"""Fewer and cheaper pieces for the whole-ship models, without changing what is seen from outside.

`join` makes one box of straight runs cut into short lengths; `trim` drops the faces (and whole boxes)
that other boxes cover, listed per solid under `hide` for the project file."""
import math

FACES = {"west": (0, 0), "east": (0, 1), "down": (1, 0), "up": (1, 1), "north": (2, 0), "south": (2, 1)}
CELL = 32


def join(solids):
    """Level boxes of one material that meet or overlap end to end along x become one box."""
    runs, out = {}, []
    for s in solids:
        if "box" not in s or abs(s.get("turn", {}).get("deg", 0)) > .01:
            out.append(s)
            continue
        b = [round(v, 3) for v in s["box"]]
        key = (b[1], b[2], b[4], b[5], tuple(sorted(s["tex"].items())), bool(s.get("glow")))
        runs.setdefault(key, []).append((b[0], b[3], s))
    for (y0, z0, y1, z1, *_), run in runs.items():
        run.sort(key=lambda r: r[0])
        x0, x1, first = run[0]
        for a, b, s in run[1:] + [(math.inf, math.inf, None)]:
            if a <= x1 + .01:
                x1 = max(x1, b)
                continue
            out.append({**{k: v for k, v in first.items() if k != "turn"}, "box": [x0, y0, z0, x1, y1, z1]})
            x0, x1, first = a, b, s
    return out


def _spin(point, turn, back=False):
    if not turn or not turn["deg"]:
        return point
    a = "xyz".index(turn["axis"])
    i, j = (a + 1) % 3, (a + 2) % 3
    t = math.radians(-turn["deg"] if back else turn["deg"])
    p, o = list(point), turn["pivot"]
    u, v = p[i] - o[i], p[j] - o[j]
    p[i], p[j] = o[i] + u * math.cos(t) - v * math.sin(t), o[j] + u * math.sin(t) + v * math.cos(t)
    return p


def _cells(solid):
    b, turn = solid["box"], solid.get("turn")
    pts = [_spin([b[x], b[y], b[z]], turn) for x in (0, 3) for y in (1, 4) for z in (2, 5)]
    lo, hi = [min(p[k] for p in pts) for k in (0, 2)], [max(p[k] for p in pts) for k in (0, 2)]
    return [(i, j) for i in range(int(lo[0] // CELL), int(hi[0] // CELL) + 1) for j in range(int(lo[1] // CELL), int(hi[1] // CELL) + 1)]


def _inside(point, solid):
    b, p = solid["box"], _spin(point, solid.get("turn"), back=True)
    return all(b[k] - .001 <= p[k] <= b[k + 3] + .001 for k in range(3))


def _covered(solid, axis, high, grid, gone, steps=9):
    """Whether the whole face has another box right in front of it."""
    b = solid["box"]
    i, j = [k for k in range(3) if k != axis]
    for u in range(steps):
        for v in range(steps):
            p = [0, 0, 0]
            p[axis] = b[axis + 3] + .02 if high else b[axis] - .02
            for k, f in ((i, u), (j, v)):
                p[k] = b[k] + .02 + (b[k + 3] - b[k] - .04) * f / (steps - 1)
            p = _spin(p, solid.get("turn"))
            near = grid.get((int(p[0] // CELL), int(p[2] // CELL)), ())
            if not any(o is not solid and id(o) not in gone and _inside(p, o) for o in near):
                return False
    return True


def trim(groups):
    """`groups` are (name, solids); boxes nothing can see go, hidden faces of the rest are listed."""
    grid, gone = {}, set()
    boxes = [s for _, solids in groups for s in solids if "box" in s]
    for s in boxes:
        for cell in _cells(s):
            grid.setdefault(cell, []).append(s)
    for s in boxes:
        covered = [f for f, (axis, high) in FACES.items() if _covered(s, axis, high, grid, gone)]
        if len(covered) == 6:
            gone.add(id(s))
        elif covered:
            s["hide"] = sorted(set(s.get("hide", ())) | set(covered))
    return [(name, [s for s in solids if id(s) not in gone]) for name, solids in groups]
