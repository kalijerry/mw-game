"""手画的展开贴图 → 机器造型里带坐标的面片。

名字不是 `rig_` 开头的贴图算展开图：按工程文件里每个面的 UV 取样，切成不超过 16 格见方的小块，
拼进这台造型自己的几张整块贴图（`rig_art_<造型名>_<序号>`，4×4 张材质层大小），游戏不用认识整张大图。
整块贴图进客户端的图集，不占方块贴图层。
排版只看几何和 UV，只用标准库；真正取像素（[`paint`]）才要 Pillow。坐标单位 1/16 格。"""
import base64
import io
import math
import sys

from gen_bodies_extent import swung

PAGE = 16  # 一层的边长（按 16 像素材质计，也是一小块最多几格）
BLOCK = 64  # 一张整块贴图的边长，同上；客户端按 4 层宽取样，见 client/graphics 的 atlas.wgsl
# 方块每个面从外面看的左上、右上、左下、右下角：每项是 (x, y, z) 取大端（1）还是小端（0）。
CORNERS = {
    "east": ((1, 1, 1), (1, 1, 0), (1, 0, 1), (1, 0, 0)),
    "west": ((0, 1, 0), (0, 1, 1), (0, 0, 0), (0, 0, 1)),
    "up": ((0, 1, 0), (1, 1, 0), (0, 1, 1), (1, 1, 1)),
    "down": ((0, 0, 1), (1, 0, 1), (0, 0, 0), (1, 0, 0)),
    "south": ((0, 1, 1), (1, 1, 1), (0, 0, 1), (1, 0, 1)),
    "north": ((1, 1, 0), (0, 1, 0), (1, 0, 0), (0, 0, 0)),
}


def is_sheet(name):
    return name is not None and not name.startswith("rig_")


def sub(a, b):
    return [x - y for x, y in zip(a, b)]


def add(a, b, s=1.0):
    return [x + y * s for x, y in zip(a, b)]


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def unit(v):
    size = math.sqrt(dot(v, v))
    return [x / size for x in v] if size > 1e-9 else None


def turned(element, point):
    """部件自身的转角（绕自己的原点）。"""
    for k, deg in enumerate(element.get("rotation") or (0, 0, 0)):
        if abs(deg) > 1e-4:
            return swung({"axis": "xyz"[k], "deg": deg, "pivot": element.get("origin", (0, 0, 0))}, point)
    return point


def cube_faces(element):
    """[(贴图序号, [(位置, (u, v))…])]，顶点从外面看逆时针。"""
    grow = element.get("inflate", 0)
    ends = ([min(a, b) - grow for a, b in zip(element["from"], element["to"])],
            [max(a, b) + grow for a, b in zip(element["from"], element["to"])])
    out = []
    for name, face in element.get("faces", {}).items():
        index = face.get("texture")
        if index is None or index is False:
            continue  # 没贴图的面不画
        u0, v0, u1, v1 = face["uv"]
        uv = [(u0, v0), (u1, v0), (u0, v1), (u1, v1)]  # 左上、右上、左下、右下
        for _ in range(int(face.get("rotation", 0)) // 90 % 4):
            uv = [uv[2], uv[0], uv[3], uv[1]]
        points = [turned(element, [ends[hi][k] for k, hi in enumerate(c)]) for c in CORNERS[name]]
        out.append((index, [(points[i], uv[i]) for i in (2, 3, 1, 0)]))
    return out


def mesh_faces(element, axis, mid, inner):
    """圆柱、圆筒网格的面。`mid` 是轴线中点，离轴小于 `inner` 的侧壁是内壁（朝轴线）。"""
    origin = element.get("origin", (0, 0, 0))
    place = {k: add(origin, v) for k, v in element["vertices"].items()}
    k = "xyz".index(axis)
    out = []
    for face in element["faces"].values():
        index, keys = face.get("texture"), face["vertices"]
        if index is None or index is False or len(keys) < 3:
            continue
        points = [place[v] for v in keys]
        centre = [sum(p[i] for p in points) / len(points) for i in range(3)]
        radial = sub(centre, mid)
        along, radial[k] = radial[k], 0.0
        flat = max(p[k] for p in points) - min(p[k] for p in points) < .05
        outward = [(1 if along > 0 else -1) * (i == k) for i in range(3)] if flat else radial
        if not flat and math.sqrt(dot(radial, radial)) < inner:
            outward = [-c for c in radial]
        # 按绕中心的角度排好，免得四边形拧成蝴蝶结。
        normal = unit(outward)
        first = unit(sub(points[0], centre))
        second = cross(normal, first)
        order = sorted(range(len(keys)), key=lambda i: math.atan2(dot(sub(points[i], centre), second), dot(sub(points[i], centre), first)))
        out.append((index, [(turned(element, points[i]), tuple(face["uv"][keys[i]])) for i in order]))
    return out


def plane(corners):
    """面内的两根轴（尽量顺着贴图的横竖）和从面内坐标到 UV 的仿射变换。"""
    p0, t0 = corners[0]
    for i in range(1, len(corners) - 1):
        a, b = sub(corners[i][0], p0), sub(corners[i + 1][0], p0)
        normal = unit(cross(a, b))
        if normal:
            break
    else:
        return None
    du, dv = sub(corners[i][1], t0), sub(corners[i + 1][1], t0)
    det = du[0] * dv[1] - dv[0] * du[1]
    across = None
    if abs(det) > 1e-9:
        across = unit([(a[k] * dv[1] - b[k] * du[1]) / det for k in range(3)])  # ∂位置/∂u
    across = across or unit(a)
    down = cross(normal, across)
    if abs(det) > 1e-9 and dot([(b[k] * du[0] - a[k] * dv[0]) / det for k in range(3)], down) < 0:
        down = [-c for c in down]
    # 面内坐标 (s, t) 下，a、b 两条边各对应 du、dv。
    a2, b2 = (dot(a, across), dot(a, down)), (dot(b, across), dot(b, down))
    d = a2[0] * b2[1] - b2[0] * a2[1]
    linear = [[(du[k] * b2[1] - dv[k] * a2[1]) / d, (dv[k] * a2[0] - du[k] * b2[0]) / d] for k in range(2)]
    return across, down, lambda s, t: [t0[k] + linear[k][0] * s + linear[k][1] * t for k in range(2)]


def clip(points, axis, limit, keep_above):
    """凸多边形在面内坐标里按一条线裁掉一半。"""
    out = []
    inside = lambda p: (p[axis] - limit) * (1 if keep_above else -1) >= -1e-6
    for i, p in enumerate(points):
        q = points[(i + 1) % len(points)]
        if inside(p):
            out.append(p)
        if inside(p) != inside(q) and abs(q[axis] - p[axis]) > 1e-9:
            f = (limit - p[axis]) / (q[axis] - p[axis])
            out.append([p[k] + (q[k] - p[k]) * f for k in range(2)])
    return out


def flat_faces(faces):
    """同一个部件里贴在同一平面、同一套贴图对应上的面合在一起（圆柱端面的一圈扇形），省层数。"""
    out = {}
    for index, corners in faces:
        found = plane(corners)
        if not found:
            continue
        across, down, uv_at = found
        p0 = corners[0][0]
        base = uv_at(-dot(p0, across), -dot(p0, down))  # 世界原点在这个面上的投影取到的 UV
        grad = [[uv_at(c - dot(p0, across), d - dot(p0, down))[k] - base[k] for c, d in zip(across, down)] for k in range(2)]
        normal = cross(across, down)
        normal = max(normal, [-c for c in normal])
        mapping = [index, *normal, dot(p0, normal), *grad[0], *grad[1], *base]
        out.setdefault(tuple(round(v, 3) for v in mapping), (index, found, []))[2].append(corners)
    return out.values()


def patches(sheet, size, found, polygons):
    """一组共面的面切成小块：[(取样键, [(位置, 块内像素坐标)…])]。`size` 是贴图的 UV 宽高。"""
    across, down, uv_at = found
    p0 = polygons[0][0][0]
    flats = [[[dot(sub(p, p0), across), dot(sub(p, p0), down)] for p, _ in corners] for corners in polygons]
    every = [p for flat in flats for p in flat]
    lo = [min(p[k] for p in every) for k in range(2)]
    span = [max(p[k] for p in every) - lo[k] for k in range(2)]
    if min(span) < 1e-4:
        return []
    cells = [max(1, math.ceil(v - 1e-3)) for v in span]  # 每格单位一个像素
    step = [v / n for v, n in zip(span, cells)]
    uvs = [uv for corners in polygons for _, uv in corners]
    bounds = tuple(round(f(u[k] for u in uvs) / size[k], 6) for k, f in ((0, min), (1, min), (0, max), (1, max)))
    out = []
    for y in range(0, cells[1], PAGE):
        for x in range(0, cells[0], PAGE):
            w, h = min(PAGE, cells[0] - x), min(PAGE, cells[1] - y)
            at = lambda i, j: tuple(round(c / s, 6) for c, s in zip(uv_at(lo[0] + (x + i) * step[0], lo[1] + (y + j) * step[1]), size))
            key = (sheet, w, h, at(0, 0), at(w, 0), at(0, h), bounds)
            for part in flats:
                for axis, limit, above in ((0, lo[0] + x * step[0], True), (0, lo[0] + (x + w) * step[0], False),
                                           (1, lo[1] + y * step[1], True), (1, lo[1] + (y + h) * step[1], False)):
                    part = clip(part, axis, limit, above)
                area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(part, part[1:] + part[:1]))
                if len(part) < 3 or abs(area) < 1e-3:
                    continue
                out.append((key, [(add(add(p0, across, s), down, t), ((s - lo[0]) / step[0] - x, (t - lo[1]) / step[1] - y)) for s, t in part]))
    return out


def even(n):
    return n + n % 2


def pack(keys):
    """小块拼进整块贴图，位置和占地都对齐到偶数：缩小一级时不和邻居串色。返回 {键: (第几块, x, y)} 和块数。"""
    places, shelves, heights = {}, [], []  # 架子：[层, 顶, 高, 已用宽]；heights 是每层已经占掉的高
    for key in sorted(keys, key=lambda k: (-k[2], -k[1], k)):
        rw, rh = even(key[1]), even(key[2])
        shelf = next((s for s in shelves if s[2] >= rh and s[3] + rw <= BLOCK), None)
        if not shelf:
            page = next((p for p, used in enumerate(heights) if used + rh <= BLOCK), len(heights))
            if page == len(heights):
                heights.append(0)
            shelf = [page, heights[page], rh, 0]
            heights[page] += rh
            shelves.append(shelf)
        places[key] = (shelf[0], shelf[3], shelf[1])
        shelf[3] += rw
    return places, len(heights)


def layout(name, rig):
    """把各部件的 `faces`（见 [`cube_faces`]）换成 `skin` 面片。返回要画的小块和层数。

    `rig["sheets"]` 是 {贴图序号: (UV 宽, UV 高)}；排完就去掉。"""
    sizes = rig.pop("sheets", {})
    solids = [s for g in rig["groups"] for s in g["solids"] if "faces" in s]
    cut = [[p for index, found, polygons in flat_faces(s.pop("faces")) for p in patches(index, sizes[index], found, polygons)] for s in solids]
    places, pages = pack({key for faces in cut for key, _ in faces})
    for solid, faces in zip(solids, cut):
        facets, areas = [], {}
        for key, points in faces:
            page, x, y = places[key]
            tile = f"rig_art_{name}_{page}"
            areas[tile] = areas.get(tile, 0) + key[1] * key[2]
            verts = [[*(round(c, 4) for c in p), round((x + u) * 32 / PAGE), round((y + v) * 32 / PAGE)] for p, (u, v) in points]
            facets.append({"t": tile, "v": verts})
        if facets:
            solid["skin"] = facets
            solid["tex"] = {"all": max(areas, key=areas.get)}  # 图标和远处的简化画法只认一张
    return places, pages


def paint(name, places, pages, images, size=16):
    """画出这台造型的整块贴图：`images` 是 {贴图序号: data: 地址}，`size` 是一层材质的边长。"""
    from PIL import Image

    sheets, k = {}, size // PAGE
    for index in {key[0] for key in places}:
        source = images.get(index) or ""
        if not source.startswith("data:image/png;base64,"):
            raise ValueError("展开贴图要存在工程文件里（在软件里右键贴图，选择内嵌后另存）")
        sheets[index] = Image.open(io.BytesIO(base64.b64decode(source.split(",", 1)[1]))).convert("RGBA")
    out = [Image.new("RGBA", (BLOCK * k, BLOCK * k), (0, 0, 0, 255)) for _ in range(pages)]
    for key, (page, x, y) in places.items():
        sheet, w, h, at00, atw, ath, (u0, v0, u1, v1) = key
        image = sheets[sheet]
        tile = Image.new("RGBA", (w * k, h * k))
        for j in range(h * k):
            for i in range(w * k):
                a, b = (i + .5) / (w * k), (j + .5) / (h * k)
                uv = [at00[n] + (atw[n] - at00[n]) * a + (ath[n] - at00[n]) * b for n in (0, 1)]
                u, v = min(max(uv[0], u0), u1), min(max(uv[1], v0), v1)
                tile.putpixel((i, j), image.getpixel((min(int(u * image.width + 1e-6), image.width - 1),
                                                      min(int(v * image.height + 1e-6), image.height - 1))))
        if tile.getchannel("A").getextrema()[1] == 0:
            print(f"提示：{name} 有个面贴的地方是全透明的（还没画）", file=sys.stderr)
        # 凑成偶数多出来的那一行或一列，照抄边上的像素。
        if w % 2:
            out[page].paste(tile.crop((w * k - k, 0, w * k, h * k)), ((x + w) * k, y * k))
        if h % 2:
            out[page].paste(tile.crop((0, h * k - k, w * k, h * k)), (x * k, (y + h) * k))
        out[page].paste(tile, (x * k, y * k))
    return {f"rig_art_{name}_{i}": image for i, image in enumerate(out)}
