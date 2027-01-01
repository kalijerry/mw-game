"""TW 迪化街沿路网定位的老街立面、木檐与沿街灯光。"""

from math import atan2, ceil, degrees, floor, hypot

from ..furniture import _protected

NAME = "台北迪化街"
CENTER = (25.05610, 121.51000)

_WALK = {"walk", "plaza", "crossing"}
_STREET = _WALK | {"road"}
_WALL = {"brick", "concrete", "gray", "white", "black", "red", "blue", "yellow", "metal", "wood"}
_FACADE = _WALL | {"glass"}
_TEXTILE = ("red", "white", "yellow", "blue", "orange")


def _axis(rows):
    """在南京西路至民生西路一带匹配南北向道路。"""
    ranks = {}
    for row in rows:
        if row.get("bridge") or not (row["kind"] == "road" or row.get("subclass") == "pedestrian"):
            continue
        for (ax, az), (bx, bz) in zip(row["line"], row["line"][1:]):
            if abs(bz - az) < max(2, 2.5 * abs(bx - ax)):
                continue
            for z in range(max(-160, ceil(min(az, bz))), min(163, floor(max(az, bz))) + 1):
                x = ax + (bx - ax) * (z - az) / (bz - az)
                error = abs(x - (0.12 * z - 8))
                if error <= 11:
                    ranks[z] = min(ranks.get(z, (14, 0)), (error, round(x)))
    if len(ranks) < 24:
        raise ValueError("迪化街缺可核对的南北向道路")
    return {z: rank[1] for z, rank in sorted(ranks.items())}


def _air(world, x, z, y, high):
    return all(world.get(x, h, z) == "air" for h in range(y, high + 1))


def _walk_edge(world, x, z, side):
    previous = world.surface.get((x, z))
    if previous is None:
        return False
    # 市场退界处只接入源人行面，并逐格核对退界内的实际净空。
    for distance in range(12):
        cell = x - side * distance, z
        y = world.surface.get(cell)
        if y is None or abs(y - previous) > 1 or not _air(world, cell[0], z, y + 1, y + 2):
            return False
        kind = world.roads.get(cell)
        if kind in _WALK:
            return True
        if kind is not None:
            return False
        previous = y
    return False


def _frontages(world, axis, protected):
    faces = {}
    for z, center in axis.items():
        for side in (-1, 1):
            for depth in range(2, 25):
                x = center + depth * side
                porch = x - side, z
                if porch in protected or (x, z) in protected or (x, z) in world.roads or porch not in world.surface:
                    continue
                y = world.ground(*porch)
                if world.get(x, y + 2, z) not in _FACADE or world.get(x, y + 4, z) not in _FACADE:
                    continue
                if _air(world, porch[0], z, y + 1, y + 3) and _walk_edge(world, porch[0], z, side):
                    faces[side, z] = x, y
                    break
    return faces


def _details(world, faces, protected):
    paint = {}
    emitters = []
    bays = textiles = 0
    for (side, z), (x, y) in sorted(faces.items()):
        contiguous = sum(abs(faces.get((side, k), (x + 4, y))[0] - x) <= 1 for k in range(z - 2, z + 3))
        if contiguous < 3:
            continue
        porch = x - side
        if (porch, z) in protected:
            continue
        if _air(world, porch, z, y + 4, y + 4):
            warm = "brick" if z % 8 in (0, 7) else "wood"
            if z % 6 == 2 and _air(world, porch, z, y + 3, y + 3):
                paint[porch, y + 3, z] = "light"
                emitters.append((porch, y + 3, z))
            paint[porch, y + 4, z] = warm
            bays += 1
            lip = porch - side
            if world.roads.get((lip, z)) in _WALK and (lip, z) not in protected and _air(world, lip, z, y + 3, y + 4):
                paint[lip, y + 4, z] = "wood" if z % 8 in (0, 1, 6, 7) else "brick"
        shell = world.get(x, y + 3, z)
        if shell in _WALL:
            paint[x, y + 3, z] = "brick" if z % 5 in (0, 1) else "wood"
        if z % 6 in (2, 3, 4) and world.get(x, y + 1, z) == "glass":
            paint[x, y + 1, z] = _TEXTILE[(z // 6 + side) % len(_TEXTILE)]
            textiles += 1
    if not bays or not emitters:
        raise ValueError("迪化街沿街立面缺可用木檐或灯位")
    for (x, y, z), material in sorted(paint.items()):
        world.paint(x, z, y, y, material)
    return emitters, {"canopy_cells": bays, "lamps": len(emitters), "textile_windows": textiles}


def _market_site(world, protected, occupied, cells):
    for x, z in cells:
        if (x, z) in protected or (x, z) in occupied or (x, z) in world.roads or (x, z) not in world.surface:
            return False
        ground = world.ground(x, z)
        if world.get(x, ground, z) != "pavement" or not _air(world, x, z, ground + 1, ground + 6):
            return False
    return len({world.ground(x, z) for x, z in cells}) == 1


def _cloth_market(world, axis, protected):
    """从已接入人行面的退界中安排可辨识的临时布市棚档。"""
    colors = ("red", "orange", "green", "blue")
    lights, layouts = [], []
    occupied = set()
    for z in range(-58, 113, 8):
        if z not in axis:
            continue
        for side, setbacks in ((-1, (8, 16)), (1, (8,))):
            for depth in setbacks:
                x = axis[z] + side * depth
                booth = {(x + side * u, z + v) for u in range(5) for v in range(6)}
                margin = {(x + side * u, z + v) for u in range(-1, 6) for v in range(-1, 7)}
                if not _market_site(world, protected, occupied, margin):
                    continue
                if not _walk_edge(world, x, z + 3, side):
                    continue
                ground = world.ground(x, z)
                color = colors[(z // 8 + depth // 8 - side) % len(colors)]
                layouts.append((x, z, side, ground, color))
                occupied.update(booth)
    for x, z, side, ground, color in layouts:
        for u in range(5):
            for v in range(6):
                a, b = x + side * u, z + v
                roof = "white" if v in (0, 5) or (v == 2 and u > 0) else color
                world.paint(a, b, ground + 4, ground + 4, roof)
                if u == 2 and 0 < v < 5:
                    world.paint(a, b, ground + 5, ground + 5, color)
                if u in (0, 4) and v in (0, 5):
                    world.paint(a, b, ground + 1, ground + 3, "wood")
                if u == 2 and 0 < v < 5:
                    world.paint(a, b, ground + 1, ground + 1, "wood")
                    if v != 3:
                        textile = _TEXTILE[(v + z // 8) % len(_TEXTILE)]
                        world.paint(a, b, ground + 2, ground + 2, textile)
        world.paint(x, z + 2, ground + 3, ground + 3, "light")
        lights.append((x, ground + 3, z + 2))
    planters = 0
    for z in range(-50, 111, 40):
        if z not in axis:
            continue
        x = axis[z] - 24
        if not any(hypot(x - a, z - b) < 16 for a, b, _, _, _ in layouts):
            continue
        bed = {(x + dx, z + dz) for dx in (-1, 0, 1) for dz in (-1, 0, 1)}
        if not _market_site(world, protected, occupied, bed):
            continue
        ground = world.ground(x, z)
        for a, b in sorted(bed):
            world.paint(a, b, ground + 1, ground + 1, "soil" if (a, b) == (x, z) else "brick")
            world.paint(a, b, ground + 3, ground + 4, "leaves")
        world.paint(x, z, ground + 2, ground + 3, "wood")
        world.paint(x, z, ground + 5, ground + 5, "leaves")
        planters += 1
    return lights, planters


def _ray(world, eye, point):
    target = tuple(coordinate + 0.5 for coordinate in point)
    steps = max(1, ceil(hypot(*(b - a for a, b in zip(eye, target))) * 3))
    for n in range(1, steps + 1):
        cell = tuple(floor(a + (b - a) * n / steps) for a, b in zip(eye, target))
        if world.get(*cell) != "air":
            return cell == point
    return False


def _pose(eye, target, pitch):
    yaw = degrees(atan2(target[0] + 0.5 - eye[0], eye[2] - target[2] - 0.5))
    return (*eye, round(yaw, 1), pitch)


def _views(world, lamps, axis, market):
    focus = min(market or lamps, key=lambda p: (abs(p[2] - 42), p))
    nearby = [p for p in lamps if hypot(p[0] - focus[0], p[2] - focus[2]) <= 32]
    candidates = []
    for (x, z), kind in sorted(world.roads.items()):
        d = hypot(x - focus[0], z - focus[2])
        if kind not in _STREET or not 8 <= d <= 27 or abs(x - axis.get(z, x)) > 16:
            continue
        y = world.ground(x, z)
        if not _air(world, x, z, y + 1, y + 2):
            continue
        eye = x + 0.5, y + 2.55, z + 0.5
        if _ray(world, eye, focus):
            visible = sum(_ray(world, eye, p) for p in nearby)
            candidates.append((visible, kind in _WALK, z, x, eye))
    if not candidates:
        raise ValueError("迪化街无可见沿街灯位的地面机位")
    night = max(candidates)[-1]
    alternatives = [row for row in candidates if hypot(row[-1][0] - night[0], row[-1][2] - night[2]) >= 4]
    street = max(alternatives or candidates, key=lambda row: (row[2], row[0], row[1], row[3]))[-1]
    roof = focus[0], focus[1] + 1, focus[2]
    ridge = [(x, y + 1, z) for x, y, z in nearby if not market or (x, y, z) in market]
    above = []
    for dx, dz in ((24, 28), (-24, 28), (24, -28), (-24, -28), (0, 38), (0, -38)):
        x, z = focus[0] + dx, focus[2] + dz
        for height in (30, 38, 45):
            y = focus[1] + height
            eye = x + 0.5, y + 0.5, z + 0.5
            if (x, z) in world.surface and _air(world, x, z, y - 1, y + 1) and _ray(world, eye, roof):
                count = sum(_ray(world, eye, p) for p in ridge)
                above.append((count, -height, eye))
    if not above:
        raise ValueError("迪化街无无遮挡的低空机位")
    eye = max(above)[-1]
    pitch = -degrees(atan2(eye[1] - roof[1] - 0.5, hypot(eye[0] - focus[0], eye[2] - focus[2])))
    return {"street": _pose(street, focus, 4), "night": _pose(night, focus, 11),
            "above": _pose(eye, roof, round(pitch, 1))}


def polish(world, doors, data):
    """沿有效临街立面布置设计化铺面细节，保留车道和所有入户净空。"""
    axis = _axis(data["roads"])
    protected = _protected(doors)
    lamps, report = _details(world, _frontages(world, axis, protected), protected)
    market, planters = _cloth_market(world, axis, protected)
    report.update(market_stalls=len(market), tree_planters=planters)
    return {**_views(world, market + lamps, axis, market), "report": report}
