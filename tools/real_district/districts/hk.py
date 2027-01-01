"""HK 入坡段的有顶梯道、边坡和日夜机位。"""

from collections import defaultdict, deque
from math import atan2, ceil, degrees, hypot

NAME = "中环至半山扶梯"
CENTER = (22.28205, 114.15390)

# 从低处入口至山腰的查找范围。实际铺设沿输入步道矢量。
_SPINE = ((110, -199), (105, -172), (51, -117), (3, -64), (-2, -2), (-44, -12),
          (-80, 33), (-102, 54), (-129, 84), (-158, 115), (-187, 143), (-225, 181))
_WALK = {"walk", "plaza", "crossing"}
_STEPS = {(1, 0): "stair_e", (0, 1): "stair_s", (-1, 0): "stair_w", (0, -1): "stair_n"}


def _distance(point, a, b):
    dx, dz = b[0] - a[0], b[1] - a[1]
    rx, rz = point[0] - a[0], point[1] - a[1]
    d = dx * dx + dz * dz
    t = min(1, max(0, (rx * dx + rz * dz) / d)) if d else 0
    return hypot(rx - t * dx, rz - t * dz)


def _in_corridor(point):
    return any(_distance(point, a, b) < 14 for a, b in zip(_SPINE, _SPINE[1:]))


def _cells(line):
    cells = []
    for a, b in zip(line, line[1:]):
        steps = max(1, ceil(2 * hypot(b[0] - a[0], b[1] - a[1])))
        for i in range(steps + 1):
            x, z = (round(p + (q - p) * i / steps) for p, q in zip(a, b))
            if not cells or (x, z) != cells[-1]:
                if cells and x != cells[-1][0] and z != cells[-1][1]:
                    cells.append((x, cells[-1][1]))
                cells.append((x, z))
    return cells


def _exit_space(doors):
    protected = set()
    for door in doors:
        x, z, dx, dz = (door[k] for k in ("x", "z", "dx", "dz"))
        protected.update((x + forward * dx - side * dz, z + forward * dz + side * dx)
                         for forward in range(-1, 7) for side in (-2, -1, 0, 1, 2))
    return protected


def _free(world, cell, bottom, top):
    return all(world.get(cell[0], y, cell[1]) == "air" for y in range(bottom, top + 1))


def _routes(world, data, protected):
    candidates = set()
    graph = defaultdict(set)
    for road in data["roads"]:
        if road["kind"] != "walk" or road.get("tunnel"):
            continue
        hint = road.get("subclass") in ("steps", "escalator") or road.get("class") in ("steps", "escalator")
        active = []
        runs = []
        for cell in _cells(road["line"]):
            if (cell in world.surface and cell not in protected and world.roads.get(cell) != "water"
                    and _in_corridor(cell) and (road.get("bridge") or world.roads.get(cell) != "road")
                    and _free(world, cell, world.ground(*cell) + 1, world.ground(*cell) + 3)):
                active.append(cell)
            elif active:
                runs.append(active)
                active = []
        runs.append(active)
        for run in runs:
            for a, b in zip(run, run[1:]):
                graph[a].add(b)
                graph[b].add(a)
            if len(run) < 8:
                continue
            delta = abs(world.ground(*run[0]) - world.ground(*run[-1]))
            if not hint and not road.get("bridge") and delta < max(3, len(run) / 8):
                continue
            canonical = tuple(run)
            candidates.add((min(canonical, canonical[::-1]), bool(road.get("bridge"))))
    def rank(item):
        route, bridge = item
        return not bridge, -sum(world.roads.get(cell) == "road" for cell in route), route
    return sorted(candidates, key=rank), graph


def _bridge_profile(world, route):
    profile = [world.ground(*cell) + (5 if world.roads.get(cell) == "road" else 0) for cell in route]
    for i in range(1, len(profile)):
        profile[i] = max(profile[i], profile[i - 1] - 1)
    for i in range(len(profile) - 2, -1, -1):
        profile[i] = max(profile[i], profile[i + 1] - 1)
    return profile


def _landing(world, route, graph):
    required = _bridge_profile(world, route)[-1]
    if required == world.ground(*route[-1]):
        return ()
    queue = deque([(route[-1], required, ())])
    seen = set(route)
    while queue:
        cell, floor, extension = queue.popleft()
        if len(extension) >= 24:
            continue
        for neighbor in sorted(graph[cell]):
            if neighbor in seen:
                continue
            ground = world.ground(*neighbor)
            height = max(ground + (5 if world.roads.get(neighbor) == "road" else 0), floor - 1)
            if height > floor + 1 or not _free(world, neighbor, ground + 1, height + 3):
                continue
            seen.add(neighbor)
            path = extension + (neighbor,)
            if height == ground:
                return path
            queue.append((neighbor, height, path))
    return None


def _deck(world, route, bridge, protected):
    levels = [world.ground(*cell) for cell in route]
    required = _bridge_profile(world, route) if bridge else levels
    # Both ends of an elevated segment need a landing at the street level.
    if required[0] != levels[0] or required[-1] != levels[-1]:
        return None
    if any(abs(a - b) > 1 for a, b in zip(required, required[1:])):
        return None
    for cell, ground, floor in zip(route, levels, required):
        if cell in protected or not 0 <= floor < 376:
            return None
        if not _free(world, cell, ground + 1, floor + 3):
            return None
    return required


def _slope_cover(world, route, levels, protected, used):
    route_set = set(route)
    steps = {}
    for a, b, low, high in zip(route, route[1:], levels, levels[1:]):
        if low == high:
            continue
        if high < low:
            a, b = b, a
        steps.setdefault(a, set()).add(_STEPS[b[0] - a[0], b[1] - a[1]])
    for i, ((x, z), floor) in enumerate(zip(route, levels)):
        world.paint(x, z, floor, floor, "gray" if i % 9 else "yellow")
        shapes = steps.get((x, z), ())
        if shapes:
            world.paint(x, z, floor + 1, floor + 1, next(iter(shapes)) if len(shapes) == 1 else "slab")
        if i < 2 or i >= len(route) - 2:
            continue
        roof = floor + 4
        if _free(world, (x, z), roof, roof):
            world.paint(x, z, roof, roof, "light" if i % 8 == 4 else "gray")
        nx, nz = route[i + 1]
        for sign in (-1, 1):
            flank = x + sign * (nz - z), z - sign * (nx - x)
            if (flank in route_set or flank in protected or flank in used
                    or flank not in world.surface or world.roads.get(flank) in ("water", "road")):
                continue
            px, pz = flank
            ground = world.ground(px, pz)
            if not -2 <= floor - ground <= 12 or not _free(world, flank, ground + 1, roof):
                continue
            world.paint(px, pz, roof, roof, "gray")
            if i % 8 == 2 and world.roads.get(flank) not in _WALK:
                world.paint(px, pz, ground + 1, roof - 1, "metal")
            elif world.roads.get(flank) not in _WALK and floor >= ground:
                world.paint(px, pz, floor + 1, floor + 1, "glass")


def _cut_faces(world, footpath, protected):
    for x, z in sorted(footpath):
        low = world.ground(x, z)
        for dx, dz in _STEPS:
            side = x + dx, z + dz
            if side in footpath or side in protected or side not in world.surface or side in world.roads:
                continue
            high = world.ground(*side)
            if high - low >= 3:
                a, b = side
                for y in range(low + 1, high):
                    if world.get(a, y, b) in ("stone", "soil"):
                        world.paint(a, b, y, y, "stone" if (y + a + b) % 3 else "concrete")


def _yaw(start, target):
    return round(degrees(atan2(target[0] - start[0], start[1] - target[1])), 1)


def _view(world, anchor, target, pitch=4, kinds=_WALK):
    options = [cell for cell, kind in world.roads.items()
               if kind in kinds and hypot(cell[0] - anchor[0], cell[1] - anchor[1]) < 24
               and _free(world, cell, world.ground(*cell) + 1, world.ground(*cell) + 3)]
    x, z = min(options, key=lambda cell: (hypot(cell[0] - anchor[0], cell[1] - anchor[1]), cell),
               default=anchor)
    return x + 0.5, world.surface.get((x, z), 64) + 2.6, z + 0.5, _yaw((x, z), target), pitch


def polish(world, doors, data):
    """在可核对的路径矢量上铺装静态梯道，保留真实地形作为标高依据。"""
    protected = _exit_space(doors)
    used = set()
    paths = []
    spans = []
    candidates, graph = _routes(world, data, protected)
    for route, bridge in candidates:
        if bridge:
            tail = _landing(world, route, graph)
            if tail is None:
                continue
            route = route + tail
            head = _landing(world, route[::-1], graph)
            if head is None:
                continue
            route = head[::-1] + route
        if used.intersection(route):
            continue
        levels = _deck(world, route, bridge, protected)
        if levels is None:
            continue
        if levels[-1] < levels[0]:
            route, levels = route[::-1], levels[::-1]
        _slope_cover(world, route, levels, protected, used)
        used.update(route)
        paths.append((route, levels))
        if bridge:
            spans.extend(cell for cell in route if world.roads.get(cell) == "road")
    _cut_faces(world, used, protected)
    street = _view(world, (39, -84), (-15, -8))
    if paths:
        route, levels = min(paths, key=lambda entry: (-abs(entry[1][-1] - entry[1][0]), entry[0]))
        x, z = route[0]
        street = x + 0.5, levels[0] + 2.6, z + 0.5, _yaw(route[0], route[min(18, len(route) - 1)]), 8
    hill = _view(world, (-111, 86), (46, -89), -8)
    x, z = -168, 139
    horizon = max(world.surface.values(), default=93)
    views = {"street": street, "hill": hill,
             "above": (x + 0.5, horizon + 96, z + 0.5, _yaw((x, z), (16, -59)), -41)}
    if spans:
        bx, bz = min(spans, key=lambda cell: ((cell[0] - 3) ** 2 + (cell[1] + 56) ** 2, cell))
        views["bridge"] = _view(world, (bx - 18, bz), (bx, bz), 12, _WALK | {"road"})
    return views
