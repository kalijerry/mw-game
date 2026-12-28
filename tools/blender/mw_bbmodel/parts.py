"""原件里的一个元素 ⇄ 模型空间里的一组面。只用标准库。

面是 `{"points": [(x, y, z)…], "uvs": [(u, v)…], "texture": 序号或 None}`，
从外面看逆时针，UV 以贴图的 uv 单位计、左上为原点。"""
import math

from .space import angles_of, apply, around, flip, matrix, tidy, tidy3

# 每个面四角按贴图的左上、右上、右下、左下排；0 取小端、1 取大端。
CORNERS = {
    "north": ((1, 1, 0), (0, 1, 0), (0, 0, 0), (1, 0, 0)),
    "south": ((0, 1, 1), (1, 1, 1), (1, 0, 1), (0, 0, 1)),
    "east": ((1, 1, 1), (1, 1, 0), (1, 0, 0), (1, 0, 1)),
    "west": ((0, 1, 0), (0, 1, 1), (0, 0, 1), (0, 0, 0)),
    "up": ((0, 1, 0), (1, 1, 0), (1, 1, 1), (0, 1, 1)),
    "down": ((0, 0, 1), (1, 0, 1), (1, 0, 0), (0, 0, 0)),
}


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(v):
    far = math.sqrt(dot(v, v))
    return tuple(c / far for c in v) if far > 1e-9 else (0.0, 0.0, 0.0)


def mean(points):
    return tuple(sum(p[k] for p in points) / len(points) for k in range(3))


def ring_order(points):
    """四边形的点在建模软件里可以乱序存，按绕中心的角度排好。"""
    centre = mean(points)
    normal = (0.0, 0.0, 0.0)
    for i in range(1, len(points) - 1):
        n = cross(sub(points[i], points[0]), sub(points[i + 1], points[0]))
        if dot(n, normal) < 0:
            n = tuple(-c for c in n)
        normal = tuple(a + b for a, b in zip(normal, n))
    a = unit(sub(points[0], centre))
    b = cross(unit(normal), a)
    order = sorted(range(len(points)), key=lambda i: math.atan2(dot(sub(points[i], centre), b), dot(sub(points[i], centre), a)) % (2 * math.pi))
    return order


def has_area(points):
    n = (0.0, 0.0, 0.0)
    for i in range(1, len(points) - 1):
        n = tuple(a + b for a, b in zip(n, cross(sub(points[i], points[0]), sub(points[i + 1], points[0]))))
    return dot(n, n) > 1e-6


def cube_faces(element):
    """薄片（某一向厚度为零）只有两个大面看得见，侧面不进场景。"""
    grow = element.get("inflate", 0)
    pairs = list(zip(element["from"], element["to"], element.get("stretch") or (1, 1, 1)))
    lo = [(a + b) / 2 - (abs(b - a) / 2 + grow) * s for a, b, s in pairs]
    hi = [(a + b) / 2 + (abs(b - a) / 2 + grow) * s for a, b, s in pairs]
    turn, origin = matrix(element.get("rotation") or (0, 0, 0)), element.get("origin") or (0, 0, 0)
    out = []
    for key, face in element.get("faces", {}).items():
        points = [around([hi[k] if c[k] else lo[k] for k in range(3)], origin, turn) for c in CORNERS[key]]
        u1, v1, u2, v2 = face.get("uv") or (0, 0, 16, 16)
        base = [(u1, v1), (u2, v1), (u2, v2), (u1, v2)]
        step = int(face.get("rotation") or 0) // 90
        texture = face.get("texture")
        if not has_area(points):
            continue
        uvs = [base[(i - step) % 4] for i in range(4)]
        # CORNERS 从外面看是顺时针，倒过来给，面才朝外。
        out.append({"points": points[::-1], "uvs": uvs[::-1], "texture": None if texture is False else texture})
    return out


def mesh_faces(element):
    turn = matrix(element.get("rotation") or (0, 0, 0))
    origin = element.get("origin") or (0, 0, 0)
    places = {k: tuple(o + c for o, c in zip(origin, apply(turn, v))) for k, v in element["vertices"].items()}
    out = []
    for face in element["faces"].values():
        keys = face["vertices"]
        if len(keys) == 4:
            keys = [keys[i] for i in ring_order([places[k] for k in keys])]
        if len(keys) < 3:
            continue
        uvs = [tuple(face.get("uv", {}).get(k, (0, 0))) for k in keys]
        texture = face.get("texture")
        out.append({"points": [places[k] for k in keys], "uvs": uvs, "texture": None if texture is False else texture})
    return out


def faces_of(element):
    """元素的面；定位点之类没有面的给 None。"""
    kind = element.get("type", "cube")
    if kind == "cube":
        return cube_faces(element)
    return mesh_faces(element) if kind == "mesh" and element.get("faces") else None


def same(a, b, tol=0.02):
    """两组面是不是一回事（顶点、UV、贴图都没变）。"""
    if len(a) != len(b):
        return False

    def key(face):
        return tuple(round(c + 0.0137, 1) for c in mean(face["points"]))

    for x, y in zip(sorted(a, key=key), sorted(b, key=key)):
        if x["texture"] != y["texture"] or len(x["points"]) != len(y["points"]):
            return False
        for point, uv in zip(x["points"], x["uvs"]):
            if not any(math.dist(point, p) < tol and math.dist(uv, q) < tol for p, q in zip(y["points"], y["uvs"])):
                return False
    return True
