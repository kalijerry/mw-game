"""七街口的中央日晷、步行缘和地面视角。"""
from math import atan2, degrees, hypot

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


def _pose(world, preferred, target):
    choices = []
    for x, z in _disk(*preferred, 10):
        street = world.roads.get((x, z))
        if street not in STREET:
            continue
        y = world.ground(x, z) + 2
        if not _open(world, x, z, y - 1, y + 1):
            continue
        tx, ty, tz = target
        distance = max(abs(tx - x), abs(tz - z))
        if any(world.get(round(x + (tx - x) * i / distance),
                         round(y + (ty - y) * i / distance),
                         round(z + (tz - z) * i / distance)) not in {"air", "glass"}
               for i in range(2, max(2, distance - 6))):
            continue
        choices.append((street not in WALK, (x - preferred[0]) ** 2 + (z - preferred[1]) ** 2, x, z))
    if not choices:
        return None
    _, _, x, z = min(choices)
    y = world.ground(x, z) + 2
    tx, ty, tz = target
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
        camera = _pose(world, preferred, (x, y + 6, z))
        if camera:
            result[name] = camera
    return result
