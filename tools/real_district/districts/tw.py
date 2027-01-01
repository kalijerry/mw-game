"""TW 站前步行区的局部骑楼、地景标线和日夜机位。"""

from math import atan2, degrees

NAME = "台北西门町"
CENTER = (25.04350, 121.50570)

# 本地格坐标。范围和构件尺寸按体素化构图取整。
_EXIT = (187, 91)
_HALL = (116, 165)
_WALK = {"walk", "plaza", "crossing"}
_CARDINAL = ((1, 0), (0, 1), (-1, 0), (0, -1))
_PANELS = ("red", "blue", "white", "yellow", "gray")
_MASONRY = {"brick", "concrete", "gray", "white", "black", "red", "blue", "yellow", "stone", "metal"}
_FACADE = _MASONRY | {"glass"}


def _near(a, b, distance):
    return (a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 <= distance ** 2


def _door_space(doors):
    space = set()
    for door in doors:
        x, z, dx, dz = (door[k] for k in ("x", "z", "dx", "dz"))
        space.update((x + i * dx - j * dz, z + i * dz + j * dx)
                     for i in range(-1, 7) for j in (-2, -1, 0, 1, 2))
    return space


def _open(world, cell):
    if cell not in world.surface:
        return False
    x, z = cell
    y = world.ground(x, z)
    return all(world.get(x, y + i, z) == "air" for i in (1, 2, 3))


def _facade(world, cell, normal, doorway):
    x, z = cell
    dx, dz = normal
    wall = x - dx, z - dz
    if wall not in world.surface or wall in world.roads or not _open(world, cell):
        return False
    y = world.ground(x, z)
    levels = (4,) if doorway else (2, 4)
    return all(world.get(wall[0], y + i, wall[1]) in _FACADE for i in levels)


def _arcade(world, protected):
    facades = set()
    for (x, z), kind in world.roads.items():
        if kind not in _WALK or not -180 <= x <= 207 or not -155 <= z <= 104:
            continue
        for dx, dz in _CARDINAL:
            if _facade(world, (x, z), (dx, dz), (x, z) in protected):
                facades.add((x, z, dx, dz))
    for x, z, dx, dz in sorted(facades):
        # Require a run of five adjacent facade cells to carry a shared eave.
        if sum((x - i * dz, z + i * dx, dx, dz) in facades for i in range(-2, 3)) < 4:
            continue
        sky = x + dx, z + dz
        y = world.ground(x, z)
        if sky not in world.surface or world.roads.get(sky) not in _WALK or not _open(world, sky):
            continue
        if world.get(x, y + 4, z) != "air" or world.get(sky[0], y + 4, sky[1]) != "air":
            continue
        if abs(world.ground(*sky) - y) > 1:
            continue
        lane = x + 2 * dx, z + 2 * dz
        wide = (world.roads.get(lane) in _WALK and _open(world, lane)
                and abs(world.ground(*lane) - y) <= 1)
        along = z if dx else x
        world.paint(x, z, y + 4, y + 4, "concrete")
        world.paint(sky[0], sky[1], y + 4, y + 4, "gray")
        if along % 7 == 0 and wide and (x, z) not in protected:
            world.paint(x, z, y + 1, y + 3, "concrete")
        if along % 7 == 3 and world.get(x, y + 5, z) == "air":
            color = _PANELS[(along // 7 + (x if dx else z)) % len(_PANELS)]
            world.paint(x, z, y + 5, y + 5, color)
            if world.get(x, y + 6, z) == "air":
                world.paint(x, z, y + 6, y + 6, "light")


def _station_floor(world, protected):
    cx, cz = _EXIT
    colors = ("red", "orange", "yellow", "green", "blue", "purple")
    for x in range(cx - 8, cx + 8):
        for z in range(cz - 5, cz + 5):
            cell = x, z
            if cell in protected or world.roads.get(cell) not in _WALK or not _open(world, cell):
                continue
            # Short colored rows cross the pedestrian axis; the original roadway remains through-passable.
            stripe = z - cz + 4 + (x - cx) // 4
            if 0 <= stripe < len(colors):
                y = world.ground(x, z)
                world.paint(x, z, y, y, colors[stripe])


def _inside(ring, x, z):
    return sum((az > z) != (bz > z) and x < ax + (bx - ax) * (z - az) / (bz - az)
               for (ax, az), (bx, bz) in zip(ring, ring[1:] + ring[:1])) % 2


def _hall_trim(world, data, protected):
    # The footprint selects the historic hall. Refinish its exposed walls at their existing dimensions.
    for building in data.get("buildings", ()):
        ring = building["ring"]
        if not _inside(ring, *_HALL):
            continue
        xs, zs = zip(*ring)
        if max(xs) - min(xs) > 115 or max(zs) - min(zs) > 115:
            return
        for x in range(max(world.low, int(min(xs)) - 1), min(world.high, int(max(xs)) + 2)):
            for z in range(max(world.low, int(min(zs)) - 1), min(world.high, int(max(zs)) + 2)):
                if (x, z) in protected or not _inside(ring, x + 0.5, z + 0.5):
                    continue
                floor = world.ground(x, z)
                for rise in range(2, 12):
                    y = floor + rise
                    if world.get(x, y, z) not in _MASONRY:
                        continue
                    if any(not _inside(ring, x + dx + 0.5, z + dz + 0.5)
                           and world.get(x + dx, y, z + dz) == "air" for dx, dz in _CARDINAL):
                        world.paint(x, z, y, y, "white" if rise in (4, 9) else "brick")
        return


def _yaw(start, target):
    return round(degrees(atan2(target[0] - start[0], start[1] - target[1])), 1)


def _street_view(world, anchor, target, pitch=4):
    safe = [cell for cell, kind in world.roads.items()
            if kind in _WALK and _near(cell, anchor, 28) and _open(world, cell)]
    x, z = min(safe, key=lambda cell: (abs(cell[0] - anchor[0]) + abs(cell[1] - anchor[1]), cell),
               default=anchor)
    return x + 0.5, world.surface.get((x, z), 50) + 2.6, z + 0.5, _yaw((x, z), target), pitch


def polish(world, doors, data):
    """修饰已有建筑和步行面，返回共用于白天和夜间的机位。"""
    protected = _door_space(doors)
    _arcade(world, protected)
    _station_floor(world, protected)
    _hall_trim(world, data, protected)
    x, z = 185, 155
    roof = max((world.ground(a, b) for a, b in world.surface if _near((a, b), (x, z), 22)), default=50)
    return {
        "street": _street_view(world, (190, 104), (168, 30)),
        "arcade": _street_view(world, (161, 0), (137, -61)),
        "night": _street_view(world, (121, 104), (113, 94), pitch=12),
        "above": (x + 0.5, roof + 76, z + 0.5, _yaw((x, z), (95, 25)), -43),
    }
