"""两边的坐标和角度换算。只用标准库。

建模原件：Y 朝上，北是 -Z，16 单位一格，角度按 Z·Y·X（先绕 X）。
Blender：Z 朝上，一格 = 1 单位，北是 +Y。位置 (x, y, z) → (x, -z, y) / 16。"""
import math

AXES = ((1, 0, 0), (0, 1, 0), (0, 0, 1))


def to_scene(p):
    return (p[0] / 16, -p[2] / 16, p[1] / 16)


def to_model(p):
    return (p[0] * 16, p[2] * 16, -p[1] * 16)


def scene_angles(r):
    """原件的三个角度（度）→ Blender 'XZY' 次序的欧拉角（弧度）。"""
    return (math.radians(r[0]), math.radians(-r[2]), math.radians(r[1]))


def model_angles(e):
    return (math.degrees(e[0]), math.degrees(e[2]), -math.degrees(e[1]))


def mul(a, b):
    return tuple(tuple(sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)) for i in range(3))


def apply(m, v):
    return tuple(sum(m[i][k] * v[k] for k in range(3)) for i in range(3))


def flip(m):
    return tuple(zip(*m))


def matrix(angles):
    """Rz · Ry · Rx。"""
    out = AXES
    for axis, deg in zip((2, 1, 0), (angles[2], angles[1], angles[0])):
        c, s = math.cos(math.radians(deg)), math.sin(math.radians(deg))
        a, b = (axis + 1) % 3, (axis + 2) % 3
        m = [list(row) for row in AXES]
        m[a][a], m[a][b], m[b][a], m[b][b] = c, -s, s, c
        out = mul(out, m)
    return out


def angles_of(m):
    """`matrix` 的反算，给出两组解。"""
    flat = math.hypot(m[0][0], m[1][0])
    if flat < 1e-6:
        y = math.atan2(-m[2][0], flat)
        x = math.atan2(-m[1][2], m[1][1])
        return [tuple(math.degrees(v) for v in (x, y, 0.0))]
    out = []
    for cos_y in (flat, -flat):
        sign = math.copysign(1, cos_y)
        x = math.atan2(sign * m[2][1], sign * m[2][2])
        y = math.atan2(-m[2][0], cos_y)
        z = math.atan2(sign * m[1][0], sign * m[0][0])
        out.append(tuple(math.degrees(v) for v in (x, y, z)))
    return out


def around(p, origin, turn):
    """点绕 `origin` 按矩阵转。"""
    return tuple(o + c for o, c in zip(origin, apply(turn, [v - o for v, o in zip(p, origin)])))


def tidy(v, digits=4):
    """取四位小数；离整齐的值只差单精度误差时贴过去。"""
    near = round(float(v) * 64) / 64
    v = near if abs(v - near) < 2e-4 else round(float(v), digits)
    return int(v) if v == int(v) else v


def tidy3(v):
    return [tidy(c) for c in v]
