"""改过或新做的一组面 → 原件元素：长方体认成 `cube`，其余是 `mesh`。只用标准库。"""
import math
from itertools import permutations, product

from .parts import CORNERS, cross, dot, mean, sub, unit
from .space import angles_of, apply, around, flip, matrix, tidy, tidy3


# 每根轴的（小端面, 大端面）。
SIDES = (("west", "east"), ("down", "up"), ("north", "south"))


def normal_of(points):
    n = (0.0, 0.0, 0.0)
    for i in range(1, len(points) - 1):
        n = tuple(a + b for a, b in zip(n, cross(sub(points[i], points[0]), sub(points[i + 1], points[0]))))
    return unit(n)


def weld(faces):
    """相同位置的点合成一个：返回点表和每个面的点号。"""
    points, seen, loops = [], {}, []
    for face in faces:
        loop = []
        for p in face["points"]:
            key = tuple(round(c * 200) for c in p)
            if key not in seen:
                seen[key] = len(points)
                points.append(p)
            loop.append(seen[key])
        loops.append(loop)
    return points, loops


def box_axes(points, loops):
    """长方体或薄片：从一个角出发的三条互相垂直的方向（薄片第三条是长度为零的法线）。"""
    flat = len(points) == 4 and len(loops) in (1, 2)
    if not flat and (len(points) != 8 or len(loops) != 6):
        return None
    if any(len(set(loop)) != 4 for loop in loops):
        return None
    near = set()
    for loop in loops:
        for i, v in enumerate(loop):
            if 0 in (v, loop[i - 1]) and v != loop[i - 1]:
                near.add(v + loop[i - 1])
    if len(near) != (2 if flat else 3):
        return None
    edges = [sub(points[i], points[0]) for i in sorted(near)]
    units = [unit(e) for e in edges]
    if flat:
        edges.append((0.0, 0.0, 0.0))
        units.append(unit(cross(units[0], units[1])))
    if any(abs(dot(units[i], units[(i + 1) % 3])) > 2e-3 for i in range(3)):
        return None
    for p in points:  # 每个点都要是这几条边张成的盒子的一个角（细长件按绝对距离算）
        corner = points[0]
        for e in edges:
            if dot(e, e) and dot(sub(p, points[0]), e) > dot(e, e) / 2:
                corner = tuple(c + d for c, d in zip(corner, e))
        if math.dist(p, corner) > .03:
            return None
    return units


def frame(units, wanted):
    """三个方向各配给哪根局部轴、哪个朝向：挑和原来角度最接近、转的轴最少的。"""
    best = None
    for order in permutations(range(3)):
        for signs in product((1, -1), repeat=3):
            cols = [tuple(signs[k] * c for c in units[order[k]]) for k in range(3)]
            if dot(cross(cols[0], cols[1]), cols[2]) < .5:
                continue
            turn = flip(cols)
            for angles in angles_of(turn):
                angles = tuple((a + 180) % 360 - 180 for a in angles)
                far = sum(abs((a - w + 180) % 360 - 180) for a, w in zip(angles, wanted))
                score = (round(far, 2), sum(abs(a) > 1e-2 for a in angles)) if any(wanted) else (
                    sum(abs(a) > 1e-2 for a in angles), round(far, 2))
                if best is None or score < best[0]:
                    best = (score, angles)
    return best[1]


def cube_of(faces, old):
    """认得出长方体就给出元素的几何字段。"""
    points, loops = weld(faces)
    units = box_axes(points, loops)
    if not units:
        return None
    wanted = tuple(old.get("rotation") or (0, 0, 0)) if old else (0, 0, 0)
    angles = tidy3(frame(units, wanted))
    turn = matrix(angles)
    origin = list(old["origin"]) if old and old.get("origin") else tidy3(mean(points))
    local = [around(p, origin, flip(turn)) for p in points]
    lo = [min(p[k] for p in local) for k in range(3)]
    hi = [max(p[k] for p in local) for k in range(3)]
    out, skew = {}, False
    for face, loop in zip(faces, loops):
        normal = apply(flip(turn), normal_of(face["points"]))
        axis = max(range(3), key=lambda k: abs(normal[k]))
        key = SIDES[axis][normal[axis] > 0]
        if key in out:
            return None
        others = [k for k in range(3) if k != axis]
        sides = [tuple(local[i][k] - (lo[k] + hi[k]) / 2 > 0 for k in others) for i in loop]
        corners = [tuple(bool(c[k]) for k in others) for c in CORNERS[key]]
        if set(sides) != set(corners):
            return None
        uvs = [face["uvs"][sides.index(c)] for c in corners]
        entry = {"uv": None, "texture": face["texture"]}
        for step in range(4):
            base = [uvs[(j + step) % 4] for j in range(4)]
            if all(abs(base[i][n] - base[j][n]) < .02 for i, j, n in ((0, 3, 0), (1, 2, 0), (0, 1, 1), (2, 3, 1))):
                entry["uv"] = [tidy(v) for v in (*base[0], *base[2])]
                if step:
                    entry["rotation"] = step * 90
                break
        if entry["uv"] is None:
            skew = True
            entry["uv"] = [tidy(f(uv[n] for uv in uvs)) for f in (min,) for n in (0, 1)] + [
                tidy(max(uv[n] for uv in uvs)) for n in (0, 1)]
        out[key] = entry
    for key, face in (old or {}).get("faces", {}).items() if old and old.get("type", "cube") == "cube" else ():
        if key not in out and min(b - a for a, b in zip(lo, hi)) < 1e-3:  # 薄片看不见的侧面照旧留着
            out[key] = face
    fields = {"type": "cube", "from": tidy3(lo), "to": tidy3(hi), "origin": origin, "rotation": angles,
              "faces": {k: out[k] for k in CORNERS if k in out}}
    return fields, skew


def lean(faces):
    """新做的圆柱整根歪着：按端面的朝向算出绕哪根轴转了多少。"""
    weights = []
    for face in faces:
        n = normal_of(face["points"])
        for entry in weights:
            if abs(dot(n, entry[0])) > .9999:
                entry[1] += len(face["points"])
                break
        else:
            weights.append([n, len(face["points"])])
    n = max(weights, key=lambda e: e[1])[0]
    flat = [k for k in range(3) if abs(n[k]) < 1e-3]
    if len(flat) != 1:
        return (0, 0, 0)
    axis = flat[0]
    a, b = (axis + 1) % 3, (axis + 2) % 3
    angle = math.degrees(math.atan2(n[b], n[a]))
    angle = (angle + 45) % 90 - 45
    return tuple(tidy(angle) if k == axis else 0 for k in range(3))


def mesh_of(faces, old):
    points, loops = weld(faces)
    if old and old.get("type") == "mesh":
        origin, angles = list(old.get("origin") or (0, 0, 0)), list(old.get("rotation") or (0, 0, 0))
    else:
        origin = tidy3((min(p[k] for p in points) + max(p[k] for p in points)) / 2 for k in range(3))
        angles = list(lean(faces))
    back = flip(matrix(angles))
    keys = [f"v{i}" for i in range(len(points))]
    vertices = {k: tidy3(apply(back, sub(p, origin))) for k, p in zip(keys, points)}
    out = {}
    for n, (face, loop) in enumerate(zip(faces, loops)):
        ids = [keys[i] for i in loop]
        out[f"f{n}"] = {"vertices": ids, "uv": {k: tidy3(uv) for k, uv in zip(ids, face["uvs"])}, "texture": face["texture"]}
    return {"type": "mesh", "origin": origin, "rotation": angles, "vertices": vertices, "faces": out}


def element_of(faces, old, name, ident):
    """(元素, 提示)。旧元素里不认识的字段原样带着。"""
    keep = {k: v for k, v in (old or {}).items() if k not in ("from", "to", "vertices", "faces", "inflate", "stretch", "type")}
    note = None
    if found := cube_of(faces, old):
        fields, skew = found
        if skew:
            note = "UV 不是矩形，长方体只能记矩形，已按外框记下"
        keep.setdefault("box_uv", False)
    else:
        fields = mesh_of(faces, old)
        keep.pop("box_uv", None)
    return {**keep, **fields, "name": name, "uuid": ident}, note
