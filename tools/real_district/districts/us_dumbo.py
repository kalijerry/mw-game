"""US 丹波街区的水街拱门、桥面和桥头广场。"""

from math import atan2, ceil, degrees, floor, hypot, sqrt
from statistics import median

NAME = "纽约丹波街区"
CENTER = (40.7033, -73.9895)
ANCHORAGE = "plot-00037"
PIERS = ("plot-00025", "plot-00026")
WEST, EAST = (75, 31), (125, 9)
OPEN_WIDTH = 14
OPEN_HEIGHT = 14
ROADWAY = {"road", "crossing", "rail", "water"}


def _segment(point, a, b):
    dx, dz = b[0] - a[0], b[1] - a[1]
    span = hypot(dx, dz)
    if span <= 0:
        return hypot(point[0] - a[0], point[1] - a[1]), (0, 0)
    ux, uz = dx / span, dz / span
    t = min(span, max(0, (point[0] - a[0]) * ux + (point[1] - a[1]) * uz))
    return hypot(point[0] - a[0] - t * ux, point[1] - a[1] - t * uz), (ux, uz)


def _axes(data):
    roads = data.get("roads", ())
    walks = [(a, b) for r in roads if r["kind"] == "walk" and not r.get("bridge")
             for a, b in zip(r["line"], r["line"][1:]) if hypot(b[0] - a[0], b[1] - a[1]) >= 4]
    portals = []
    for reference in (WEST, EAST):
        matches = [(_segment(reference, a, b)[0], a, b) for a, b in walks
                   if abs(b[0] - a[0]) >= 1.5 * abs(b[1] - a[1])]
        if not matches:
            raise ValueError("水街拱门缺少两侧真实步行线")
        gap, a, b = min(matches)
        if gap > 11:
            raise ValueError("水街拱门步行线偏离桥口")
        portals.append(((a[0] + b[0]) / 2, (a[1] + b[1]) / 2))
    west, east = portals
    span = hypot(east[0] - west[0], east[1] - west[1])
    if not 39 <= span <= 68:
        raise ValueError("水街拱门两侧步行线不连续")
    axis = (east[0] - west[0]) / span, (east[1] - west[1]) / span
    center = (east[0] + west[0]) / 2, (east[1] + west[1]) / 2
    bridges = []
    for road in roads:
        if road["kind"] != "road" or not road.get("bridge"):
            continue
        for a, b in zip(road["line"], road["line"][1:]):
            gap, direction = _segment(center, a, b)
            if gap <= 24 and hypot(b[0] - a[0], b[1] - a[1]) >= 120:
                if abs(axis[0] * direction[0] + axis[1] * direction[1]) < 0.3:
                    bridges.append((gap, tuple(a), tuple(b), direction))
    if not bridges:
        raise ValueError("缺少跨越水街的真实桥梁轴线")
    _, bridge_a, bridge_b, bridge_axis = min(bridges)
    return center, axis, (bridge_a, bridge_b, bridge_axis)


def _ring_contains(x, z, ring):
    return bool(sum((a[1] > z) != (b[1] > z) and
                    x < a[0] + (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1])
                    for a, b in zip(ring, (*ring[1:], ring[0]))) % 2)


def _structure(world, data):
    objects = {row["id"]: row for row in data["buildings"]}
    if ANCHORAGE not in objects or any(pier not in objects for pier in PIERS):
        raise ValueError("桥门承台或侧墩轮廓缺失")
    if not {ANCHORAGE, *PIERS} <= set(data.get("reserved", ())):
        raise ValueError("桥门承台和侧墩未从自动建筑层预留")
    shells = {}
    for key in (ANCHORAGE, *PIERS):
        ring = objects[key]["ring"]
        xx, zz = zip(*ring)
        for x in range(floor(min(xx)), ceil(max(xx))):
            for z in range(floor(min(zz)), ceil(max(zz))):
                if (x, z) in world.surface and _ring_contains(x + 0.5, z + 0.5, ring):
                    shells[x, z] = objects[key]["height"]
    return shells


def _local(cell, center, axis):
    dx, dz = cell[0] - center[0], cell[1] - center[1]
    return dx * axis[0] + dz * axis[1], -dx * axis[1] + dz * axis[0]


def _project(center, axis, along, side):
    return (round(center[0] + along * axis[0] - side * axis[1]),
            round(center[1] + along * axis[1] + side * axis[0]))


def _protected(doors):
    return {(door["x"] + a * door["dx"] + b * door["dz"], door["z"] + a * door["dz"] - b * door["dx"])
            for door in doors for a in range(-2, 6) for b in range(-2, 3)}


def _arch(world, shells, center, axis, protected):
    floor_path = {_project(center, axis, along, side) for along in range(-31, 32) for side in range(-5, 6)}
    floor_path = {p for p in floor_path if p in world.surface and p not in protected
                  and world.roads.get(p) not in ROADWAY}
    if len(floor_path) < 400:
        raise ValueError("桥下水街缺少连续的地面走廊")
    level = round(median(world.ground(*p) for p in floor_path))
    if any(abs(world.ground(*p) - level) > 2 for p in floor_path):
        raise ValueError("桥下水街底图高差超出拱门样板范围")
    for x, z in sorted(floor_path):
        y = world.ground(x, z)
        for yy in range(y + 1, y + 3):
            if world.get(x, yy, z) != "air":
                raise ValueError(f"桥下水街的预留净空被占用：{(x, yy, z)}")
    for x, z in sorted(floor_path):
        y = world.ground(x, z)
        world.paint(x, z, y, y, "pavement" if (x + z) % 6 else "stone")
    stone = 0
    for (x, z), height in sorted(shells.items()):
        if (x, z) in protected:
            continue
        along, side = _local((x + 0.5, z + 0.5), center, axis)
        y0 = world.ground(x, z)
        if abs(side) < OPEN_WIDTH / 2:
            half = OPEN_WIDTH / 2
            clearance = OPEN_HEIGHT - half + sqrt(max(0, half * half - side * side))
            low = max(y0 + 1, level + ceil(clearance))
        else:
            low = y0 + (4 if world.roads.get((x, z)) in ROADWAY else 1)
        if (x, z) in floor_path:
            low = max(low, y0 + 4)
        top = level + round(height)
        if low > top:
            continue
        material = "stone" if (floor(along / 4) + floor(side / 4)) % 3 else "pavement"
        world.paint(x, z, low, top, material)
        if low > y0 + 3 and abs(side) < OPEN_WIDTH / 2:
            world.paint(x, z, low, low, "concrete")
        stone += top - low + 1
    return level, stone, floor_path


def _deck(world, bridge, height):
    a, b, axis = bridge
    span = hypot(b[0] - a[0], b[1] - a[1])
    cos_x, sin_z = axis
    columns = 0
    for x, z in world.surface:
        along, side = _local((x + 0.5, z + 0.5), a, (cos_x, sin_z))
        if not (0 <= along < span and abs(side) <= 17):
            continue
        if world.ground(x, z) >= height - 1:
            continue
        edge = abs(side) >= 15.5
        world.paint(x, z, height - 1, height - 1, "gray")
        world.paint(x, z, height, height, "gray" if edge else "asphalt")
        if edge:
            rib = round(along) % 12
            top = height + 2 if abs(side) < 16.2 else height + 1
            world.paint(x, z, height + 1, top, "metal")
            if abs(side) >= 16.3:
                if rib in (0, 6):
                    world.paint(x, z, height + 1, height + 7, "gray")
                else:
                    yy = height + 2 + min(rib, 12 - rib) % 5
                    world.paint(x, z, yy, yy, "metal")
                world.paint(x, z, height + 7, height + 7, "gray")
        columns += 1
    return columns


def _lights(world, center, axis, level):
    count = 0
    for along in (-20, -13, -6, 1, 8, 15, 21):
        for side in (-5, 5):
            x, z = _project(center, axis, along, side)
            for y in range(level + 5, level + 13):
                if world.get(x, y, z) != "air":
                    if all(world.get(x, yy, z) == "air" for yy in (y - 2, y - 1)):
                        world.paint(x, z, y - 1, y - 1, "metal")
                        world.paint(x, z, y - 2, y - 2, "light")
                        count += 1
                    break
    return count


def _plaza(world, center, axis, floor_path, protected):
    count = 0
    for along in (31, 36, 41):
        for side in (-10, 10):
            x, z = _project(center, axis, along, side)
            row = [(x, z), (x + 1, z), (x + 2, z)]
            if any(p not in world.surface or p in protected or p in floor_path or
                   world.roads.get(p) in ROADWAY for p in row):
                continue
            if any(world.get(a, world.ground(a, b) + yy, b) != "air" for a, b in row for yy in (1, 2, 3)):
                continue
            for i, (a, b) in enumerate(row):
                y = world.ground(a, b)
                world.paint(a, b, y + 1, y + 1, "stone" if i == 1 else "slab")
            world.paint(x + 1, z, world.ground(x + 1, z) + 2, world.ground(x + 1, z) + 2, "leaves")
            count += 1
    return count


def _camera(position, target):
    x, y, z = position
    dx, dy, dz = (b - a for a, b in zip(position, target))
    return x, y, z, round(degrees(atan2(dx, -dz)), 2), round(degrees(atan2(dy, hypot(dx, dz))), 2)


def _street(world, center, axis, along, level, aim_along=None):
    place = _project(center, axis, along, 0)
    area = [(x, z) for x in range(place[0] - 4, place[0] + 5) for z in range(place[1] - 4, place[1] + 5)
            if (x, z) in world.surface and world.roads.get((x, z)) != "water"
            and all(world.get(x, world.ground(x, z) + h, z) == "air" for h in (1, 2, 3))]
    if not area:
        raise ValueError("水街拱门外没有可拍摄的地面机位")
    x, z = min(area, key=lambda p: (hypot(p[0] - place[0], p[1] - place[1]), p))
    aim = _project(center, axis, -along * 0.25 if aim_along is None else aim_along, 0)
    return _camera((x + 0.5, world.ground(x, z) + 2.55, z + 0.5), (aim[0], level + 5, aim[1]))


def polish(world, doors, data):
    """以承台轮廓和实测路网对齐高架与桥下步行空间。"""
    center, axis, bridge = _axes(data)
    shells = _structure(world, data)
    protected = _protected(doors)
    level, arch, path = _arch(world, shells, center, axis, protected)
    deck = _deck(world, bridge, level + round(next(row["height"] for row in data["buildings"]
                                                  if row["id"] == ANCHORAGE)))
    lights = _lights(world, center, axis, level)
    seats = _plaza(world, center, axis, path, protected)
    if not arch or not deck or not lights:
        raise ValueError("水街拱门或桥面未找到可精修的实体")
    aerial_x, aerial_z = _project(center, axis, 47, 13)
    mouth_x, mouth_z = _project(center, axis, 21, 2)
    return {
        "street": _street(world, center, axis, -32, level),
        "night": _street(world, center, axis, 38, level, aim_along=13),
        "above": _camera((aerial_x + 0.5, level + 41, aerial_z + 0.5),
                         (mouth_x + 0.5, level + 12, mouth_z + 0.5)),
        "report": {"arch_voxels": arch, "deck_columns": deck, "arch_lights": lights,
                   "paved_columns": len(path), "plaza_seats": seats},
    }
