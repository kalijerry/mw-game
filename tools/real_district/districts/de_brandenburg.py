"""勃兰登堡门的双排列柱、五通廊和广场机位。"""
from math import atan2, ceil, degrees, floor, hypot

NAME = "柏林勃兰登堡门"
CENTER = (52.51627, 13.37769)
PIERS = (-16, -10, -4, 4, 10, 16)
PORTALS = (-13, -7, 0, 7, 13)
WALK = {"walk", "plaza", "road", "crossing"}


def _axis(data):
    candidates = []
    approaches = set()
    for road in data.get("roads", ()):
        if road.get("kind") not in {"walk", "road"} or road.get("bridge"):
            continue
        for (ax, az), (bx, bz) in zip(road["line"], road["line"][1:]):
            dx, dz = bx - ax, bz - az
            length = hypot(dx, dz)
            if length <= 4 or abs(dx) < 0.96 * length:
                continue
            if max(ax, bx) < -80 or min(ax, bx) > 80:
                continue
            intercept = az - ax * dz / dx
            if abs(intercept) > 8:
                continue
            if min(ax, bx) < -10:
                approaches.add(-1)
            if max(ax, bx) > 10:
                approaches.add(1)
            direction = 1 if dx > 0 else -1
            candidates.append((abs(intercept), -length, dx * direction / length, dz * direction / length))
    if approaches != {-1, 1}:
        raise ValueError("城门东西两端缺少可校验的源道路")
    _, _, dx, dz = min(candidates)
    return dx, dz


def _layout(world, axis):
    dx, dz = axis
    local = {}
    for x in range(-19, 20):
        for z in range(-37, 38):
            u, v = x * dx + z * dz, z * dx - x * dz
            if abs(u) <= 6.5 and abs(v) <= 32.5 and (x, z) in world.surface:
                local[x, z] = u, v
    return local


def _doorways(doors):
    protected = {tuple(cell) for door in doors for cell in door.get("path", ())}
    for door in doors:
        x, z, dx, dz = (door[key] for key in ("x", "z", "dx", "dz"))
        protected.update((x + along * dx - side * dz, z + along * dz + side * dx)
                         for along in range(7) for side in (-1, 0, 1))
    return protected


def _temple(plan, x, z, u, v, base):
    au, av = abs(u), abs(v)
    d = min(abs(v - p) for p in PIERS)
    r = hypot(au - 4, d)
    if r <= 1.85:
        for y in (1, 2, 13, 14):
            plan[x, base + y, z] = "white" if y in (2, 14) else "stone"
    if r <= 1.35 or (au < 3.7 and d < 0.8):
        for y in range(3, 13):
            plan[x, base + y, z] = "concrete" if y not in (4, 11) else "white"
    if au <= 6.15 and av <= 17.8:
        for y in range(15, 20):
            if (y in (16, 17) and au > 5.25 and round(v) % 3 == 1):
                material = "stone"
            else:
                material = "white" if y in (15, 18, 19) else "concrete"
            plan[x, base + y, z] = material
    if au <= 5.25 and av <= 16.75:
        plan[x, base + 20, z] = "gray"
    if au <= 3.6 and av <= 7.4:
        plan[x, base + 21, z] = "concrete"
        plan[x, base + 22, z] = "white"
    # 车驾及四匹马在东侧形成绿色剪影，保留檐口层次。
    horse = min(abs(v - p) for p in (-4.5, -1.5, 1.5, 4.5))
    if horse < 0.8:
        if -0.2 <= u <= 3.2:
            plan[x, base + 23, z] = "green"
        if 0.3 <= u <= 3.9:
            plan[x, base + 24, z] = "green"
        if 2.1 <= u <= 3.6:
            plan[x, base + 25, z] = "green"
    if -3.4 <= u <= 0.2 and av < 2.8:
        plan[x, base + 23, z] = "gray"
    if -2.6 <= u <= -1.0 and av < 1.25:
        for y in range(24, 27):
            plan[x, base + y, z] = "green"


def _wing(plan, x, z, u, v, base):
    av = abs(v)
    if not 19 <= av <= 31.5:
        return
    post = min(abs(av - p) for p in (20, 24, 28, 31))
    if (abs(abs(u) - 4) < 0.85 and post < 0.78) or (-4.8 < u < -3.6 and av >= 29):
        for y in range(1, 9):
            plan[x, base + y, z] = "white" if y in (2, 8) else "concrete"
    if abs(u) <= 5:
        plan[x, base + 9, z] = "white"
        if abs(u) < 4.25 and av > 19.5:
            plan[x, base + 10, z] = "gray"


def _approach_cells(world, axis, offset):
    dx, dz = axis
    return {(round(step * dx - offset * dz), round(step * dz + offset * dx))
            for step in range(-11, 12)
            if (round(step * dx - offset * dz), round(step * dz + offset * dx)) in world.surface}


def _check(world, plan, doors, axis):
    protected = _doorways(doors)
    for x, y, z in plan:
        grade = world.ground(x, z)
        if ((y <= grade + 3 and (x, z) in protected)
                or (y > grade and world.get(x, y, z) != "air")
                or world.roads.get((x, z)) == "water"):
            raise ValueError("城门占位与已有建筑、地标设施或通路冲突")
    for lane in PORTALS:
        for x, z in _approach_cells(world, axis, lane):
            grade = world.ground(x, z)
            if any((x, y, z) in plan or world.get(x, y, z) != "air"
                   for y in range(grade + 1, grade + 4)):
                raise ValueError("城门五通廊的既有通行线未留净空")


def _seen(world, eye, target, shape):
    steps = max(1, ceil(max(abs(a - b) for a, b in zip(eye, target)) * 4))
    for step in range(1, steps + 1):
        cell = tuple(floor(a + (b - a) * step / steps) for a, b in zip(eye, target))
        if world.get(*cell) != "air":
            return cell in shape
    return False


def _look(eye, target):
    x, y, z = eye
    tx, ty, tz = target
    return (*eye, round(degrees(atan2(tx - x, z - tz)) % 360, 2),
            round(degrees(atan2(ty - y, hypot(tx - x, tz - z))), 2))


def _shot(world, plan, base, preferred):
    cx, cz = preferred
    candidates = []
    targets = tuple((0.5, base + height, z + 0.5) for height, z in (
        (16.5, -14), (16.5, 0), (16.5, 14), (23.5, 0), (8.5, -10), (8.5, 10)))
    for x in range(cx - 13, cx + 14):
        for z in range(cz - 13, cz + 14):
            if world.roads.get((x, z)) not in WALK:
                continue
            grade = world.ground(x, z)
            if any(world.get(x, y, z) != "air" for y in range(grade + 1, grade + 4)):
                continue
            eye = x + 0.5, grade + 2.4, z + 0.5
            visible = sum(_seen(world, eye, target, plan) for target in targets)
            if visible >= 4:
                candidates.append((-visible, (x - cx) ** 2 + (z - cz) ** 2, eye))
    if not candidates:
        raise ValueError("城门周围缺少可完整取景的步行机位")
    return _look(min(candidates)[2], (0.5, base + 12.5, 0.5))


def polish(world, doors, data):
    """依冻结东西轴建门，分别核对两列柱、五处穿行线和三个机位。"""
    axis = _axis(data)
    local = _layout(world, axis)
    base = world.ground(0, 0)
    if len(local) < 700 or base + 76 >= 384:
        raise ValueError("城门工作中心缺少足够地面范围")
    plan = {}
    for (x, z), (u, v) in sorted(local.items()):
        if abs(v) <= 18:
            _temple(plan, x, z, u, v, base)
        else:
            _wing(plan, x, z, u, v, base)
    if not plan:
        raise ValueError("城门没有可建体素")
    _check(world, plan, doors, axis)
    for x, y, z in sorted(plan):
        if y == base + 1:
            grade = world.ground(x, z)
            world.paint(x, z, min(grade + 1, y), y, plan[x, y, z])
        elif y > world.ground(x, z):
            world.paint(x, z, y, y, plan[x, y, z])
    for v in (-15, -9, 9, 15):
        for u in (-5, 5):
            x, z = round(u * axis[0] - v * axis[1]), round(u * axis[1] + v * axis[0])
            if world.get(x, base + 15, z) in {"concrete", "white"}:
                world.paint(x, z, base + 15, base + 15, "light")
    return {"street": _shot(world, plan, base, (59, -2)),
            "night": _shot(world, plan, base, (48, 21)),
            "above": _look((78, base + 58, 64), (0.5, base + 4, 0.5)),
            "report": {"gate_cells": len(plan), "passages": len(PORTALS), "doric_columns": 12,
                       "road_bearing": round(degrees(atan2(axis[0], -axis[1])) % 360, 2),
                       "model_height": 26}}
