"""FR 小丘广场的画家区、石铺地和暖灯。"""

from math import atan2, degrees, hypot

NAME = "巴黎小丘广场"
CENTER = (48.8865, 2.3408)
SQUARE = (-36, -18, 24, 17)
ART_COLORS = ("blue", "red", "green", "yellow", "purple")
NO_FIXTURE = {"road", "crossing", "rail", "water"}
NEIGHBORS = ((1, 0), (-1, 0), (0, 1), (0, -1))


def _gap(x, z, a, b):
    dx, dz = b[0] - a[0], b[1] - a[1]
    length = dx * dx + dz * dz
    t = min(1, max(0, ((x - a[0]) * dx + (z - a[1]) * dz) / length)) if length else 0
    return hypot(x - a[0] - t * dx, z - a[1] - t * dz)


def _segments(data):
    return [(a, b) for road in data.get("roads", ()) if not road.get("bridge") and road["kind"] in {"road", "walk"}
            for a, b in zip(road["line"], road["line"][1:])
            if _gap(-5, 0, a, b) <= 36]


def _approaches(doors):
    return {(door["x"] + step * door["dx"] + lane * door["dz"],
             door["z"] + step * door["dz"] - lane * door["dx"])
            for door in doors for step in range(-2, 7) for lane in range(-2, 3)}


def _open(world, cell, height=3):
    x, z = cell
    return cell in world.surface and all(world.get(x, world.ground(x, z) + dy, z) == "air"
                                         for dy in range(1, height + 1))


def _easel(color):
    return [(x, 0, 1, "wood") for x in (-1, 1)] + [
        (-1, 0, 2, "white"), (0, 0, 2, color), (1, 0, 2, "white"),
        (0, 0, 3, color), (0, -2, 1, "slab"), (1, -2, 1, "wood"),
    ]


def _awning(color):
    frame = [(x, z, y, "wood") for x in (-2, 2) for z in (-1, 1) for y in range(1, 4)]
    roof = [(x, z, 4, "white" if x % 2 else color) for x in range(-2, 3) for z in range(-1, 2)]
    return frame + roof + [(0, 0, 3, "light"), (-1, 0, 1, "wood"), (0, 0, 1, "wood"), (1, 0, 1, "wood")]


def _place(world, changes, cell, design, direction, allowed):
    x, z = cell
    y = world.ground(x, z)
    fixture = {(x + dx, y + level, z + dz * direction): material for dx, dz, level, material in design}
    columns = {at[::2] for at in fixture}
    if not columns <= allowed:
        return False
    if any(abs(world.ground(*at) - y) > 1 for at in columns):
        return False
    if any(at in changes or world.get(*at) != "air" for at in fixture):
        return False
    changes.update(fixture)
    # Adjacent displays need enough space for the visitor to walk around them.
    allowed.difference_update(columns)
    return True


def _choose_fixture(world, changes, goal, design, direction, allowed):
    points = sorted((p for p in allowed if hypot(p[0] - goal[0], p[1] - goal[1]) <= 8),
                    key=lambda p: (hypot(p[0] - goal[0], p[1] - goal[1]), p))
    return any(_place(world, changes, p, design, direction, allowed) for p in points)


def _front_lights(world, plaza, protected, changes):
    count = 0
    for x, z in sorted(plaza):
        for dx, dz in NEIGHBORS:
            wall = x + dx, z + dz
            if wall in plaza or wall in protected or wall not in world.surface:
                continue
            if world.roads.get(wall) in NO_FIXTURE:
                continue
            y = world.ground(x, z)
            if world.get(*((wall[0], y + 2, wall[1]))) != "glass":
                continue
            if world.get(wall[0], y + 1, wall[1]) not in {"glass", "wood", "brick"}:
                continue
            if (wall[0] * 3 + wall[1]) % 13 != 0:
                continue
            cell = (wall[0], y + 2, wall[1])
            if cell not in changes:
                changes[cell] = "light"
                count += 1
    return count


def _camera(position, target):
    x, y, z = position
    dx, dy, dz = (b - a for a, b in zip(position, target))
    return x, y, z, round(degrees(atan2(dx, -dz)), 2), round(degrees(atan2(dy, hypot(dx, dz))), 2)


def _street(world, plaza, changes, goal, target):
    candidates = [p for p in plaza
                  if all((p[0], world.ground(*p) + dy, p[1]) not in changes for dy in (1, 2, 3))]
    x, z = min(candidates, key=lambda p: (hypot(p[0] - goal[0], p[1] - goal[1]), p))
    return _camera((x + 0.5, world.ground(x, z) + 2.55, z + 0.5), target)


def polish(world, doors, data):
    """以广场周边实际地面及道路为约束布置展架、摊棚和灯光。"""
    segments = _segments(data)
    if not segments:
        raise ValueError("小丘广场周边缺少可复核的道路轴线")
    a, b, c, d = SQUARE
    protected = _approaches(doors)
    plaza = {(x, z) for x in range(a, c + 1) for z in range(b, d + 1)
             if (x, z) not in protected and world.roads.get((x, z)) not in NO_FIXTURE
             and _open(world, (x, z))}
    if len(plaza) < 80:
        raise ValueError("小丘广场无足够连续开敞铺装")
    allowed = {p for p in plaza if abs(p[1]) >= 3 and all(_gap(*p, aa, bb) > 2.2 for aa, bb in segments)}
    changes = {}
    easels = awnings = posts = 0
    for direction in (-1, 1):
        for i, x in enumerate((-25, -15, -5, 5, 15)):
            color = ART_COLORS[(i + (direction > 0)) % len(ART_COLORS)]
            easels += _choose_fixture(world, changes, (x, direction * 6), _easel(color), direction, allowed)
        for i, x in enumerate((-19, -1, 17)):
            color = ("red", "green", "blue")[i]
            awnings += _choose_fixture(world, changes, (x, direction * 13), _awning(color), direction, allowed)
    for goal in ((-30, -8), (-29, 10), (19, -7), (19, 11)):
        posts += _choose_fixture(world, changes, goal, [(0, 0, y, "metal") for y in (1, 2, 3)] +
                                 [(0, 0, 4, "light"), (0, 0, 5, "metal")], 1, allowed)
    if easels + awnings < 3:
        raise ValueError("小丘广场的画家区与现有通路重叠")
    glazing = _front_lights(world, plaza, protected, changes)
    paving = {p for p in plaza if abs(p[0] + 5) <= 25 and abs(p[1]) <= 12}
    y = world.ground(*min(plaza, key=lambda p: (hypot(p[0] + 5, p[1]), p)))
    # The eastern opening looks down the aisle, with booths on both sides.
    street = _street(world, plaza, changes, (18, 2), (-9, y + 2, 0))
    night = street
    for x, z in sorted(paving):
        y0 = world.ground(x, z)
        material = "pavement" if (x // 4 + z // 4) % 4 else "stone"
        world.paint(x, z, y0, y0, material)
    for (x, yy, z), material in sorted(changes.items()):
        world.paint(x, z, yy, yy, material)
    return {
        "street": street, "night": night,
        "above": _camera((-43, y + 58, 39), (-3, y + 2, -1)),
        "report": dict(easels=easels, awnings=awnings, lanterns=posts + glazing, paving=len(paving)),
    }
