"""FR 圣米歇尔广场的喷泉、桥头和机位。"""

from math import atan2, cos, degrees, hypot, radians, sin, sqrt
from statistics import median

NAME = "巴黎圣米歇尔广场"
CENTER = (48.8530, 2.3440)
FOUNTAIN = (-22, -19)
BRIDGE = (47, -121)
BLOCKED = {"road", "crossing", "rail", "water"}


def _door_clearance(doors):
    clear = set()
    for entry in doors:
        x, z, dx, dz = (entry[k] for k in ("x", "z", "dx", "dz"))
        clear.update((x + step * dx + lane * dz, z + step * dz - lane * dx)
                     for step in range(-1, 6) for lane in range(-2, 3))
    return clear


def _orient(origin, across, along, a, b):
    return (round(origin[0] + a * across[0] + b * along[0]),
            round(origin[1] + a * across[1] + b * along[1]))


def _fountain(world, protected):
    x0, z0 = FOUNTAIN
    angle = radians(34)
    forward, sideways = (sin(angle), -cos(angle)), (cos(angle), sin(angle))
    surface = [world.ground(*cell) for a in range(-4, 5) for b in (5, 6, 7)
               if (cell := _orient(FOUNTAIN, sideways, forward, a, b)) in world.surface
               and world.roads.get(cell) not in BLOCKED]
    if not surface:
        raise ValueError("圣米歇尔喷泉周围没有可用铺装面")
    y0 = round(median(surface))
    cells = {}

    def part(a, b, low, high, material):
        x, z = _orient((x0, z0), sideways, forward, a, b)
        pos = x, z
        if pos in protected or world.roads.get(pos) in BLOCKED or pos not in world.surface:
            return
        for y in range(max(y0 + low, world.ground(x, z) + 1), min(y0 + high + 1, 384)):
            cells[x, y, z] = material

    for a in range(-7, 8):
        for b in (-1, 0):
            part(a, b, 1, 24, "white")
        part(a, 1, 1, 4, "stone")
        part(a, 1, 19, 21, "stone")
        part(a, 1, 22, 23, "white")
        if abs(a) <= 5:
            part(a, 0, 25, 25, "stone")
        if abs(a) <= 3:
            part(a, 0, 26, 26, "white")
        opening = 14 + round(sqrt(max(0, 16 - a * a)))
        part(a, 0, 6, opening, "gray" if abs(a) <= 4 else "white")
        if abs(a) <= 4:
            part(a, 1, opening + 1, 19, "stone")
    for a in (-6, -4, 4, 6):
        part(a, 1, 5, 17, "red")
        part(a, 2, 4, 5, "stone")
        part(a, 2, 17, 18, "white")
        part(a, 1, 23, 24, "gray")

    for a in range(-3, 4):
        part(a, 2, 5, 8 if abs(a) <= 1 else 7, "gray")
    for a in (-2, -1, 0, 1, 2):
        part(a, 2, 11 if a else 9, 12 if a else 14, "metal" if a else "gray")
    part(1, 2, 13, 14, "metal")
    part(0, 3, 3, 6, "glass")

    for a in (-6, 6):
        part(a, 5, 3, 4, "gray")
        part(a, 6, 3, 3, "gray")
        part(a, 4, 4, 5, "gray")
        part(a, 6, 4, 4, "light")
    ring = set()
    for x in range(x0 - 13, x0 + 14):
        for z in range(z0 - 13, z0 + 14):
            a = (x - x0) * sideways[0] + (z - z0) * sideways[1]
            b = (x - x0) * forward[0] + (z - z0) * forward[1]
            if b >= 3 and (a / 7) ** 2 + ((b - 6) / 5) ** 2 <= 1:
                pos = x, z
                if pos in world.surface and pos not in protected and world.roads.get(pos) not in BLOCKED:
                    if world.ground(x, z) <= y0:
                        ring.add(pos)
    for x, z in sorted(ring):
        cells[x, y0 + 1, z] = "stone"
        enclosed = all((x + dx, z + dz) in ring for dx, dz in ((0, 1), (1, 0), (-1, 0), (0, -1)))
        cells[x, y0 + 2, z] = "water" if enclosed else "stone"
    for (x, y, z), material in sorted(cells.items()):
        world.paint(x, z, y, y, material)
    return y0, cells


def _bridge_line(roads):
    candidates = []
    for road in roads:
        if not road.get("bridge") or road["kind"] != "road":
            continue
        for (x, z), (nx, nz) in zip(road["line"], road["line"][1:]):
            distance = hypot(nx - x, nz - z)
            if not distance:
                continue
            dx, dz = (nx - x) / distance, (nz - z) / distance
            t = max(0, min(distance, (BRIDGE[0] - x) * dx + (BRIDGE[1] - z) * dz))
            px, pz = x + t * dx, z + t * dz
            candidates.append((hypot(px - BRIDGE[0], pz - BRIDGE[1]), px, pz, dx, dz))
    if candidates:
        offset, x, z, dx, dz = min(candidates)
        if offset <= 20:
            return (x, z), (dx, dz)


def _bridge(world, data, protected):
    line = _bridge_line(data.get("roads", ()))
    if not line:
        return 0
    center, along = line
    sideways = -along[1], along[0]
    parapets = {}
    for step in range(-30, 31):
        section = [_orient(center, sideways, along, a, step) for a in range(-17, 18)]
        deck = [i for i, cell in enumerate(section) if world.roads.get(cell) in {"road", "walk"}]
        if not deck or max(deck) - min(deck) < 5:
            continue
        for i, direction in ((min(deck), -1), (max(deck), 1)):
            if i + direction not in range(len(section)):
                continue
            x, z = section[i]
            water = section[i + direction]
            if world.roads.get(water) != "water" or (x, z) in protected:
                continue
            y, level = world.ground(x, z), world.ground(*water)
            if y < level + 2 or y > 377 or world.get(x, y + 1, z) != "air":
                continue
            parapets[x, z] = y, level, step

    for (x, z), (y, level, step) in sorted(parapets.items()):
        world.paint(x, z, y + 1, y + 1, "stone")
        edge_distance = min(abs(step + 20), abs(step), abs(step - 20))
        opening = round((y - level - 1) * sqrt(max(0, 1 - (edge_distance / 9) ** 2)))
        for yy in range(level + 1 + opening, y):
            if world.get(x, yy, z) == "air":
                world.paint(x, z, yy, yy, "stone")
        if abs(step) >= 23 and step % 6 == 0 and all(world.get(x, yy, z) == "air" for yy in (y + 2, y + 3, y + 4)):
            world.paint(x, z, y + 2, y + 3, "metal")
            world.paint(x, z, y + 4, y + 4, "light")
    return len(parapets)


def _camera(position, target):
    x, y, z = position
    dx, dy, dz = (b - a for a, b in zip(position, target))
    return x, y, z, round(degrees(atan2(dx, -dz)), 2), round(degrees(atan2(dy, hypot(dx, dz))), 2)


def polish(world, doors, data):
    """精修喷泉与已有车行桥的外缘，返回可复拍机位。"""
    protected = _door_clearance(doors)
    y, fountain = _fountain(world, protected)
    bridge = _bridge(world, data, protected)
    camera_cells = [cell for cell in world.surface if hypot(cell[0] + 10, cell[1] + 44) <= 13
                    and world.roads.get(cell) in {"walk", "plaza", "road"}
                    and all(world.get(cell[0], world.ground(*cell) + h, cell[1]) == "air" for h in (1, 2))]
    x, z = min(camera_cells, key=lambda cell: (hypot(cell[0] + 10, cell[1] + 44), cell)) if camera_cells else (-10, -44)
    return {
        "street": _camera((x + 0.5, world.ground(x, z) + 1 if (x, z) in world.surface else y + 1, z + 0.5),
                          (FOUNTAIN[0], y + 10, FOUNTAIN[1])),
        "above": _camera((-110, y + 103, -143), (7, y + 6, -70)),
        "report": {"fountain_voxels": len(fountain), "bridge_edges": bridge},
    }
