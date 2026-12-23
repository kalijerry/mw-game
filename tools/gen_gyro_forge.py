#!/usr/bin/env python3
"""生成三轴天仪蓝图数据 gyro_forge.txt 和三道转环的数据 gyro_forge_rotors.txt。

依赖 numpy，只在改造型时手动运行：`python3 -B tools/gen_gyro_forge.py`。
三道环一层套一层：外环绕竖轴翻转，中环挂在外环的左右轴承上，内环挂在中环的前后轴承上。
每道环只占离炉心一段距离的球壳，所以怎么转都互相碰不到，静止的方块也都留在最外层球壳以外。
坐标以炉心正下方的平台为原点，写出时平移到控制器；转环以炉心为原点，原点在格角上。
"""

import math

import numpy as np

import gen_star_forge as kit
from box_list import encode
from gen_star_forge import DATA, ball, beam, box, cells, line, put, rot, rotor, rotors, shell, torus
from gen_star_forge_parts import houses, platform

CORE_Y = 68
CONTROLLER = (0, 1, 43)
PORTS = ["item_in", "catalyst_in", "energy_port", "residue_out", "item_out"]
# 每道环的球壳：离炉心最近和最远多少格。
SHELLS = {"inner": (18, 26.6), "middle": (26.6, 35.3), "outer": (35.3, 46.3)}


def hub(at, r, key):
    """轴承座：实心球外面套一圈亮边。"""
    ball(at, r, "G")
    way = np.array(at) + 0.5
    way = way / np.linalg.norm(way)
    for p in list(cells):
        d = np.array(p) - at
        if np.linalg.norm(d) <= r + 0.5 and abs(d @ way) < 0.6 and np.linalg.norm(d) > r - 1:
            cells[p] = key


def recolor(before, swap):
    """`before` 之后放上的格子按 `swap` 换键，让一个部件只有一种主色。"""
    for p, key in cells.items():
        if before.get(p) != key and key in swap:
            cells[p] = swap[key]


def turning():
    """转环，最里面的在最后。没转时三道环两两垂直。"""

    def outer(c):
        torus(c, 40, 2.5, 3, rot("x", math.pi / 2), "a", 32, "P", False)
        recolor({}, {"L": "P", "D": "Pr"})
        for s in (-1, 1):
            hub((s * 40 - 0.5, -0.5, -0.5), 3.6, "a")
            hub((-0.5, s * 40 - 0.5, -0.5), 3.6, "a")
            line((-0.5, s * 43, -0.5), (-0.5, s * 45, -0.5), "D")

    def middle(c):
        torus(c, 31, 2, 2.5, np.eye(3), "c", 24, "Pm", False)
        recolor({}, {"L": "Pm", "D": "Pm"})
        for s in (-1, 1):
            hub((-0.5, -0.5, s * 31 - 0.5), 3.4, "c")
            line((s * 33, -0.5, -0.5), (s * 34.4, -0.5, -0.5), "D")

    def inner(c):
        torus(c, 22.5, 1.5, 1.5, rot("z", math.pi / 2), "a", 18, "G", False)
        recolor({}, {"L": "G", "D": "G"})
        for s in (-1, 1):
            line((-0.5, -0.5, s * 24), (-0.5, -0.5, s * 25.4), "D")

    for name, build in (("outer", outer), ("middle", middle), ("inner", inner)):
        rotor(name, build)
        near, far = SHELLS[name]
        for p in rotors[name]:
            corners = [math.dist((0, 0, 0), (p[0] + i, p[1] + j, p[2] + k)) for i in (0, 1) for j in (0, 1) for k in (0, 1)]
            assert near < min(corners) and max(corners) < far, (name, p, min(corners), max(corners))


def core():
    c = (0, CORE_Y, 0)
    ball(c, 6, "h")

    def cage(la, lo, d):
        if abs(la) < 6 or lo % 45 < 9:
            return "Pm"
        return "G" if abs(abs(la) - 45) < 5 else "V"

    shell(c, 11, cage)
    for axis in np.vstack([np.eye(3), -np.eye(3)]):
        for r in range(11, 17):
            put(np.array(c) + axis * r, "a" if r > 13 else "G")
        ball(np.array(c) + axis * 11, 2, "G")


def pedestal():
    """台阶座中间的线圈柱，顶上托着外环的下轴承。"""
    top = CORE_Y - 48
    for y in range(9, top + 1):
        r = 12 - (y - 9) * 0.6
        for x in range(-13, 14):
            for z in range(-13, 14):
                d = math.hypot(x, z)
                if d > r or d < r - 1.6:
                    continue
                rib = math.degrees(math.atan2(z, x)) % 45 < 9
                put((x, y, z), "P" if rib else ("a" if y % 5 == 3 else "@coil"))
    ball((0, top - 3, 0), 3, "D")
    torus((0, top - 1, 0), 5, 1, 0.8, np.eye(3), "a", 8, "G", False)
    for k in range(8):
        a = k * math.pi / 4 + math.pi / 8
        at = lambda r, y: (r * math.cos(a), y, r * math.sin(a))
        beam(at(18, 3), at(8, top - 3), 1.2, 0.6, np.array([-math.cos(a), 0, -math.sin(a)]))
        ball(at(18, 5), 1.6, "a")


def pillars():
    """四根弯柱在塔冠合拢，吊住外环的上轴承。"""
    before = dict(cells)
    path = [(43, 1, 4), (54, 32, 3.4), (57, CORE_Y, 3), (52, 98, 2.6), (36, 119, 2.1), (11, 127, 1.4)]
    for k in range(4):
        a = k * math.pi / 2 + math.pi / 4
        ca, sa = math.cos(a), math.sin(a)
        at = lambda r, y: (r * ca, y, r * sa)
        for (r0, y0, w0), (r1, y1, w1) in zip(path, path[1:]):
            beam(at(r0, y0), at(r1, y1), w0, w1, np.array([-ca, 0, -sa]))
        foot = np.array(at(43, 1))
        box(foot - (6, 0, 6), foot + (6, 5, 6), "Z")
        for dx in (-6, 6):
            for dz in (-6, 6):
                box(foot + (dx, 0, dz), foot + (dx, 6, dz), "P")
                put(foot + (dx, 7, dz), "a")
        beam(at(52, 98), at(60, 116), 1.6, 0.6, np.array([-ca, 0, -sa]))
        ball(at(61, 119), 2.6, "a")
    recolor(before, {"G": "P", "O": "Pb"})


def horizon():
    """齐炉心高的刻度圈，把四根柱子箍在一起。"""
    torus((0, CORE_Y, 0), 57, 1.2, 1, np.eye(3), "a", 48, "Pm", False)
    for k in range(72):
        a = k * math.pi / 36
        reach = 3.4 if k % 6 == 0 else 1.6
        at = lambda r, y=0: (r * math.cos(a), CORE_Y + y, r * math.sin(a))
        line(at(58.6), at(58.6 + reach), "G")
        if k % 6 == 0:
            put(at(59.6 + reach), "a")


def crown():
    low = CORE_Y + 48
    for y in range(low, 131):
        r = 3 + (y - low) * 0.55
        for x in range(-13, 14):
            for z in range(-13, 14):
                d = math.hypot(x, z)
                if r - 1.6 < d <= r:
                    put((x, y, z), "a" if y % 5 == 2 else ("G" if y % 5 == 3 else "P"))
    ball((0, low + 3, 0), 3, "D")
    torus((0, 131, 0), 13, 1.5, 1.2, np.eye(3), "a", 16, "Pm", False)
    for y, r in ((133, 9), (137, 7), (141, 5), (145, 3.4)):
        torus((0, y, 0), r, 1, 0.7, np.eye(3), "a", 12, "G", False)
        for k in range(6):
            a = k * math.pi / 3
            line((r * math.cos(a), y, r * math.sin(a)), (0, y + 5, 0), "D")
    for y in range(131, 172):
        put((0, y, 0), "D" if y < 150 else "a")
    ball((0, 152, 0), 2.6, "V")


def front():
    """正前方开口，控制器和各个口排在进门处。"""
    for x in range(-5, 6):
        for z in range(47, 56):
            for y in (1, 2, 3):
                cells.pop((x, y, z), None)
    for s in (-6, 6):
        box((s, 1, 50), (s, 6, 52), "P")
        put((s, 7, 51), "a")
    cx, cy, cz = CONTROLLER
    for dx in range(-6, 7):
        put((cx + dx, cy, cz - 3), "D")
        put((cx + dx, cy + 1, cz - 3), "a" if dx % 3 == 0 else "Pr")
        for dy in (0, 1):
            cells.pop((cx + dx, cy + dy, cz - 1), None)
    for i, name in enumerate(PORTS):
        put((cx + i * 2 - 4, cy, cz - 2), "@" + name)
    put((cx + 6, cy, cz - 2), "@array")
    put(CONTROLLER, "@controller")


def write():
    cx, cy, cz = CONTROLLER
    head = "# 由 tools/gen_gyro_forge.py 生成，不要手改。\n"
    still = {(x - cx, y - cy, z - cz): key for (x, y, z), key in cells.items()}
    (DATA / "gyro_forge.txt").write_text(head + encode(still))
    text = head
    for name, part in rotors.items():
        text += f"> {name}\n" + encode(part)
        print(f"{name}：{len(part)} 格")
    (DATA / "gyro_forge_rotors.txt").write_text(text)
    count = {}
    for key in cells.values():
        count[key] = count.get(key, 0) + 1
    print(f"{len(cells)} 格", dict(sorted(count.items(), key=lambda t: -t[1])))


def build():
    platform(54)
    houses(42, 4)
    for p in list(cells):
        # 正前方那座让给控制台。
        if p[1] > 0 and p[2] > 22 and abs(p[0]) <= 6 and p[2] < 50:
            del cells[p]
    recolor({}, {"G": "P"})
    pedestal()
    core()
    pillars()
    horizon()
    crown()
    front()
    turning()
    for (x, y, z), key in cells.items():
        d = math.dist((x, y, z), (0, CORE_Y, 0))
        assert d + 0.87 < SHELLS["inner"][0] or d - 0.87 > SHELLS["outer"][1], (x, y, z, key, d)


if __name__ == "__main__":
    build()
    write()
