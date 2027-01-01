"""七街口的中央日晷、步行缘和地面视角。"""
from math import atan2, ceil, degrees, floor, hypot

NAME = "伦敦七街口"
CENTER = (51.513750, -0.127028)
WALK = {"walk", "plaza"}
STREET = WALK | {"road", "crossing"}
AXES = ((1, 0), (0, 1), (-1, 0), (0, -1))


def _doorways(doors):
    protected = {tuple(cell) for door in doors for cell in door.get("path", ())}
    for door in doors:
        x, z, dx, dz = (door[key] for key in ("x", "z", "dx", "dz"))
        protected.update((x + along * dx - side * dz, z + along * dz + side * dx)
                         for along in range(7) for side in (-1, 0, 1))
    return protected


def _disk(x, z, radius):
    extent = int(radius)
    return {(x + i, z + j) for i in range(-extent, extent + 1)
            for j in range(-extent, extent + 1) if i * i + j * j <= radius ** 2}


def _open(world, x, z, bottom, top):
    return all(world.get(x, y, z) == "air" for y in range(bottom, top + 1))


def _components(world, cells, gates):
    parts = []
    unseen = set(cells)
    while gates & unseen:
        start = min(gates & unseen)
        pending = [start]
        component = {start}
        unseen.remove(start)
        while pending:
            x, z = pending.pop()
            y = world.ground(x, z)
            for dx, dz in AXES:
                other = x + dx, z + dz
                if other in unseen and abs(y - world.ground(*other)) <= 1:
                    pending.append(other)
                    component.add(other)
                    unseen.remove(other)
        parts.append(component & gates)
    return parts


def _connections(world):
    cells = {(x, z) for x, z in world.surface if max(abs(x), abs(z)) <= 13
             and world.roads.get((x, z)) != "water"
             and _open(world, x, z, world.ground(x, z) + 1, world.ground(x, z) + 2)}
    gates = {cell for cell in cells if max(map(abs, cell)) == 13 and world.roads.get(cell) in STREET}
    return cells, gates, _components(world, cells, gates)


def _pillar(world, protected):
    cells, gates, connections = _connections(world)
    choices = sorted(_disk(0, 0, 2), key=lambda c: (c[0] ** 2 + c[1] ** 2, c))
    for x, z in choices:
        foot = _disk(x, z, 3.2)
        if not foot <= cells or foot & protected:
            continue
        datum = world.ground(x, z)
        if any(abs(world.ground(*cell) - datum) > 1 for cell in foot):
            continue
        if any(not _open(world, px, pz, world.ground(px, pz) + 1, datum + 3)
               for px, pz in foot) or datum + 12 >= 384:
            continue
        if (any(not _open(world, px, pz, datum + 4, datum + 4)
                for px, pz in _disk(x, z, 1.5))
                or not _open(world, x, z, datum + 5, datum + 12)
                or any(not _open(world, x + dx, z + dz, datum + 10, datum + 11) for dx, dz in AXES)):
            continue
        if _components(world, cells - foot, gates) != connections:
            continue
        for px, pz in sorted(foot):
            world.paint(px, pz, world.ground(px, pz) + 1, datum + 2, "concrete")
        for px, pz in sorted(_disk(x, z, 2.2)):
            world.paint(px, pz, datum + 3, datum + 3, "stone")
        for px, pz in sorted(_disk(x, z, 1.5)):
            world.paint(px, pz, datum + 4, datum + 4, "white")
        world.paint(x, z, datum + 5, datum + 9, "white")
        for dx, dz in ((0, 0), *AXES):
            world.paint(x + dx, z + dz, datum + 10, datum + 10, "concrete")
            world.paint(x + dx, z + dz, datum + 11, datum + 11, "blue")
        world.paint(x, z, datum + 12, datum + 12, "white")
        world.paint(x, z + 1, datum + 11, datum + 11, "yellow")
        world.paint(x, z - 1, datum + 11, datum + 11, "yellow")
        return x, datum, z
    return None


def _lights(world, protected, pillar):
    x0, _, z0 = pillar
    points = []
    for x, z in ((x0 - 11, z0 - 8), (x0 + 10, z0 + 9), (x0 - 7, z0 + 13)):
        choices = sorted(_disk(x, z, 4.2), key=lambda c: ((c[0] - x) ** 2 + (c[1] - z) ** 2, c))
        for px, pz in choices:
            cell = px, pz
            if world.roads.get(cell) not in WALK or cell in protected:
                continue
            y = world.ground(*cell)
            adjacent = {(px + dx, pz + dz) for dx, dz in AXES}
            clear_walk = sum(world.roads.get(other) in WALK and
                             _open(world, *other, world.ground(*other) + 1, world.ground(*other) + 2)
                             for other in adjacent)
            if clear_walk != 4 or not _open(world, px, pz, y + 1, y + 4):
                continue
            world.paint(px, pz, y + 1, y + 3, "black")
            world.paint(px, pz, y + 4, y + 4, "light")
            points.append((px, pz))
            break
    return points


def _ray(world, eye, target, allowed):
    length = max(abs(b - a) for a, b in zip(eye, target))
    steps = max(1, ceil(length * 8))
    for step in range(1, steps + 1):
        fraction = step / steps
        cell = tuple(floor(a + fraction * (b - a)) for a, b in zip(eye, target))
        if world.get(*cell) != "air":
            return cell in allowed
    return not allowed


def _monument_rays(eye, pillar):
    x, y, z = pillar
    cx, cz = x + 0.5, z + 0.5
    depth = hypot(cx - eye[0], cz - eye[2])
    sx, sz = (cz - eye[2]) / depth, (eye[0] - cx) / depth
    for height, width in ((1.3, 2.25), (2.7, 1.75), (4.5, 0.9),
                          (6.1, 0.35), (8.6, 0.35), (11.25, 0.8), (12.8, 0.32)):
        for side in (-width, 0, width):
            yield cx + side * sx, y + height, cz + side * sz


def _pose(world, preferred, pillar):
    px, py, pz = pillar
    radii = (3.2, 3.2, 2.2, 1.5, 0, 0, 0, 0, 0, 1, 1, 0)
    monument = {(x, py + level, z) for level, radius in enumerate(radii, start=1)
                for x, z in _disk(px, pz, radius)}
    choices = []
    for x, z in _disk(*preferred, 14):
        street = world.roads.get((x, z))
        distance = hypot(px - x, pz - z)
        if street not in STREET or not 16 <= distance <= 33:
            continue
        y = world.ground(x, z) + 2
        if not _open(world, x, z, y - 1, y + 1):
            continue
        eye = x + 0.5, y + 0.45, z + 0.5
        if not all(_ray(world, eye, target, monument) for target in _monument_rays(eye, pillar)):
            continue
        dx, dz = (px - x) / distance, (pz - z) / distance
        # 给主体两边的街角留出前景，避免近处灯柱和斜墙占据画幅。
        fringe = sum(_ray(world, eye, (eye[0] + dx * depth - dz * side, eye[1],
                                       eye[2] + dz * depth + dx * side), ())
                     for depth in (4, 7, 10) for side in (-3.0, -1.5, 1.5, 3.0))
        choices.append((-fringe, street not in WALK,
                        (x - preferred[0]) ** 2 + (z - preferred[1]) ** 2, eye))
    if not choices:
        return None
    _, _, _, (x, y, z) = min(choices)
    tx, ty, tz = px + 0.5, py + 6.4, pz + 0.5
    return (x, y, z, round(degrees(atan2(tx - x, z - tz)) % 360, 2),
            round(degrees(atan2(ty - y, hypot(tx - x, tz - z))), 2))

def polish(world, doors, data):
    """落实已知的中央地标，在真实街面选取拍摄点。"""
    protected = _doorways(doors)
    pillar = _pillar(world, protected)
    if not pillar:
        return {"report": {"pillar": None, "reason": "中心地块或辐射路线净空不足"}}
    x, y, z = pillar
    points = _lights(world, protected, pillar)
    result = {"above": (x + 28, y + 50, z + 28, 315, -52),
              "report": {"pillar": pillar, "height": 12, "lights": points,
                         "height_basis": "公开资料约40英尺，按1米体素取整，细部为原创取型"}}
    for name, preferred in (("street", (x + 18, z + 18)), ("night", (x - 17, z - 19))):
        camera = _pose(world, preferred, pillar)
        if camera:
            result[name] = camera
    return result
