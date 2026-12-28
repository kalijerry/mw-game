"""正棱柱网格和造型里的 `drum` 互转（建模软件的长方体格式没有圆柱）。"""
import math

TAU = 2 * math.pi


def plane(axis):
    """和游戏一样的两根垂直轴：下一根、下下根。"""
    return (axis + 1) % 3, (axis + 2) % 3


def ring(drum, i, r, along):
    """第 `i` 条棱在半径 `r`、轴向 `along` 处的点。"""
    axis = "xyz".index(drum["axis"])
    a, b = plane(axis)
    angle = (i + .5) / drum["sides"] * TAU + math.radians(drum.get("phase", 0))
    wide, tall = drum.get("stretch", (1, 1))
    p = [0, 0, 0]
    p[axis], p[a], p[b] = along, drum["at"][a] + math.cos(angle) * r * wide, drum["at"][b] + math.sin(angle) * r * tall
    return p


def mesh(drum, side, cap, origin):
    """顶点（相对 `origin`）和面；`side`、`cap` 是贴图序号。面从外面看是逆时针。"""
    n, hollow = drum["sides"], drum.get("hollow", 0)
    lo, hi = drum["span"]
    axis = "xyz".index(drum["axis"])
    points, faces = {}, {}

    def point(key, p):
        points[key] = [round(c - o, 4) for c, o in zip(p, origin)]
        return key

    def face(texture, *keys):
        uvs = [[0, 0], [16, 0], [16, 16], [0, 16]]
        faces[f"f{len(faces)}"] = {"vertices": list(keys), "uv": dict(zip(keys, uvs)), "texture": texture}

    rims = {}
    for name, r in (("o", drum["radius"]), ("i", hollow)):
        for end, along in (("0", lo), ("1", hi)):
            if r > 0:
                rims[name + end] = [point(f"{name}{end}_{i}", ring(drum, i, r, along)) for i in range(n)]
    if not hollow:
        for end, along in (("0", lo), ("1", hi)):
            centre = list(drum["at"])
            centre[axis] = along
            point("c" + end, centre)
    for i in range(n):
        j = (i + 1) % n
        face(side, rims["o0"][i], rims["o0"][j], rims["o1"][j], rims["o1"][i])
        if hollow:
            face(side, rims["i0"][j], rims["i0"][i], rims["i1"][i], rims["i1"][j])
            face(cap, rims["o1"][i], rims["o1"][j], rims["i1"][j], rims["i1"][i])
            face(cap, rims["o0"][j], rims["o0"][i], rims["i0"][i], rims["i0"][j])
        else:
            face(cap, "c1", rims["o1"][i], rims["o1"][j])
            face(cap, "c0", rims["o0"][j], rims["o0"][i])
    return points, faces


def hull(points):
    """平面点集的凸包顶点。"""
    points = sorted(set(points))
    turn = lambda o, a, b: (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    out = []
    for run in (points, points[::-1]):
        half = []
        for p in run:
            while len(half) > 1 and turn(half[-2], half[-1], p) <= 1e-3:
                half.pop()
            half.append(p)
        out += half[:-1]
    return out


def semi_axes(flat):
    """外圈的点落在 (x/A)² + (y/B)² = 1 上，最小二乘求 A、B；四棱解不定，按外框算。"""
    rows = [(x * x, y * y) for x, y in hull(flat)]
    xx, yy, xy = sum(u * u for u, _ in rows), sum(v * v for _, v in rows), sum(u * v for u, v in rows)
    x1, y1 = sum(u for u, _ in rows), sum(v for _, v in rows)
    det = xx * yy - xy * xy
    if det > 1e-6 * xx * yy:
        p, q = (x1 * yy - y1 * xy) / det, (y1 * xx - x1 * xy) / det
        if p > 0 and q > 0:
            return p ** -.5, q ** -.5
    return tuple(max(abs(p[k]) for p in flat) * math.sqrt(2) for k in (0, 1))


def shape(points, axis):
    """这些点若是绕 `axis` 的棱柱，给出 (圆心, 半径, 内径, 起止, 边数, 偏角, 第二根轴的拉伸)。"""
    levels = sorted({round(p[axis], 1) for p in points})
    if len(levels) != 2:
        return None
    a, b = plane(axis)
    mid = [(min(p[k] for p in points) + max(p[k] for p in points)) / 2 for k in range(3)]
    for k in (a, b):  # 奇数边的外框不对称，用平均值定圆心
        mid[k] = sum(p[k] for p in points) / len(points)
    flat = [(round(p[a] - mid[a], 3), round(p[b] - mid[b], 3)) for p in points]
    if len(hull(flat)) < 3:
        return None
    wide, tall = semi_axes(flat)
    squash = tall / wide
    if abs(squash - 1) < .01:
        squash = 1
    ends = []
    for level in levels:
        here = [(math.hypot(p[a] - mid[a], (p[b] - mid[b]) / squash), math.atan2((p[b] - mid[b]) / squash, p[a] - mid[a])) for p in points if abs(p[axis] - level) < .06]
        radius = max(r for r, _ in here)
        outer = sorted(t % TAU for r, t in here if radius - r < .1)
        inner = [r for r, _ in here if .1 < r < radius - .1]
        rest = [r for r, _ in here if r <= .1]
        n = len(outer)
        if n < 3 or len(rest) > 1 or (inner and len(inner) != n) or (inner and max(inner) - min(inner) > .1):
            return None
        gaps = [(outer[(i + 1) % n] - outer[i]) % TAU for i in range(n)]
        if any(abs(g - TAU / n) > .05 for g in gaps):
            return None
        ends.append((radius, inner[0] if inner else 0, n, outer[0]))
    (r0, h0, n0, t0), (r1, h1, n1, t1) = ends
    step = TAU / n0
    if n0 != n1 or abs(r0 - r1) > .1 or abs(h0 - h1) > .1 or abs((t0 - t1 + step / 2) % step - step / 2) > .02:
        return None
    off = (t0 - step / 2 + step / 2) % step - step / 2
    span = [min(p[axis] for p in points), max(p[axis] for p in points)]
    return mid, r0, h0, span, n0, math.degrees(off), squash


def prism(element, names, who):
    """网格元素 → `drum`。认不出正棱柱就报错。"""
    from rig_model_import import ModelError, common, single_turn, tidy

    origin = element.get("origin", (0, 0, 0))
    points = [[o + c for o, c in zip(origin, v)] for v in element["vertices"].values()]
    hint = (element.get("name") or "").split(" ")[0]
    order = sorted(range(3), key=lambda k: not hint.endswith("_" + "xyz"[k]))
    found = next(((k, s) for k in order if (s := shape(points, k))), None)
    if not found:
        raise ModelError(f"{who}：这个网格认不出来。游戏只收圆柱和圆筒（整根拉宽、拉高、拉扁都行），单独拖过顶点或歪着拉的进不了，请撤回那一步或用方块拼")
    axis, (mid, radius, hollow, span, sides, off, squash) = found
    a, b = plane(axis)
    ids = element["vertices"]
    body, cap = [], []
    for key, face in element["faces"].items():
        flat = len({round(ids[v][axis], 1) for v in face["vertices"]}) == 1
        (cap if flat else body).append(names.get(key))
    side = common(body, who)
    at = [0, 0, 0]
    at[a], at[b] = tidy(mid[a]), tidy(mid[b])
    drum = {"axis": "xyz"[axis], "at": at, "radius": tidy(radius), "hollow": tidy(hollow), "span": [tidy(v) for v in span], "sides": sides}
    tex = {"all": side}
    if any(cap) and (end := common(cap, who)) != side:
        tex["cap"] = end
    out = {"drum": drum, "tex": tex}
    turn = single_turn(element.get("rotation"), origin, who)
    if squash != 1:  # 拉成椭圆的：起始角跟着形状走，不能用转角度代替
        drum["stretch"] = [1, tidy(squash)]
        if abs(off) > .5:
            drum["phase"] = tidy(off)
    elif abs(off) > .5:
        if turn and turn["axis"] != drum["axis"]:
            raise ModelError(f"{who}：棱柱转得不正，只能绕一根轴转角度")
        centre = list(at)
        centre[axis] = tidy(sum(span) / 2)
        if turn:  # 同一根轴：两个角度加起来（绕自己轴心的那一点不改位置）
            if any(abs(turn["pivot"][k] - centre[k]) > .05 for k in (a, b)):
                raise ModelError(f"{who}：棱柱的支点要在自己的轴线上")
            turn["deg"] = tidy(turn["deg"] + off)
        else:
            turn = {"axis": drum["axis"], "deg": tidy(off), "pivot": centre}
    return {**out, "turn": turn} if turn else out
