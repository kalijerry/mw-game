"""塔桥南端的双塔、联络步道、蓝色悬索与既有车行桥面。"""
from collections import deque
from math import atan2, ceil, degrees, floor, hypot

NAME = "伦敦塔桥南端"
CENTER = (51.50490, -0.07577)
SOUTH = (12, -30)
NORTH = (44, -107)
AXIAL = ("road", "walk", "plaza", "crossing")


def _distance(point, first, last):
    dx, dz = last[0] - first[0], last[1] - first[1]
    ax, az = point[0] - first[0], point[1] - first[1]
    t = max(0, min(1, (ax * dx + az * dz) / (dx * dx + dz * dz)))
    return hypot(ax - t * dx, az - t * dz)


def _reference(data):
    lines = [(a, b) for row in data.get("roads", ()) if row.get("bridge") and row.get("kind") == "road"
             for a, b in zip(row["line"], row["line"][1:]) if a != b]
    if not lines or any(min(_distance(point, a, b) for a, b in lines) > 6
                        for point in (SOUTH, NORTH)):
        raise ValueError("塔桥两主塔未与冻结桥轴配准")
    ax, az = SOUTH
    nx, nz = NORTH
    length = hypot(nx - ax, nz - az)
    dx, dz = (nx - ax) / length, (nz - az) / length

    def transform(u, v):
        return round(ax + dx * u - dz * v), round(az + dz * u + dx * v)

    return length, (dx, dz), transform


def _reserved(doors):
    side = {tuple(cell) for door in doors for cell in door.get("path", ())}
    for door in doors:
        x, z, dx, dz = (door[key] for key in ("x", "z", "dx", "dz"))
        side.update((x + n * dx - i * dz, z + n * dz + i * dx)
                    for n in range(7) for i in (-1, 0, 1))
    return side


def _stone_stage(plan, x, z, u, v, deck):
    a, b = abs(u), abs(v)
    turret = hypot(a - 8.5, b - 10.5)
    if a <= 9.5 and 5.4 < b <= 12.3:
        edge = a >= 7.9 or b >= 10.8 or b < 6.6
        if edge:
            for y in range(1, 49):
                arch = y in (15, 16, 17, 22, 23, 24, 30, 31, 32, 40, 41, 42)
                pane = a >= 8 and 7.8 <= b <= 9.9 or b >= 11 and round(u + 1) % 5 in (0, 1)
                material = "glass" if arch and pane else "white" if y in (9, 20, 28, 38, 48) else "concrete"
                plan[x, deck + y, z] = material
    if a <= 9.5 and b <= 12.3:
        ceiling = 12 - round(5 * (b / 6) ** 2) if b <= 5.4 else 12
        y0 = ceiling if b <= 5.4 else 12
        if a >= 7.9 and b <= 5.4:
            for y in range(y0, 49):
                window = 16 <= y <= 43 and y % 8 in (0, 1, 2, 3) and round(v) % 4 in (0, 1)
                plan[x, deck + y, z] = "glass" if window else "white" if y in (20, 28, 38, 48) else "concrete"
        for y in (34, 47, 48):
            plan[x, deck + y, z] = "concrete" if y == 34 else "white"
        if (a > 8.15 or b > 11) and (round(u) + round(v)) % 3:
            plan[x, deck + 49, z] = "concrete"
    if a < 7.9 and b < 9.7:
        height = deck + 49 + round((1 - b / 9.7) * 9)
        plan[x, height, z] = "gray"
        if a >= 6.75:
            for y in range(deck + 49, height):
                plan[x, y, z] = "concrete"
    if turret < 2.7:
        for y in range(1, 53):
            plan[x, deck + y, z] = "white" if y % 9 in (0, 1) else "concrete"
    if turret < 2.35:
        for y in range(53, 63 - floor(turret * 4)):
            plan[x, deck + y, z] = "gray"
    if turret < 0.68:
        plan[x, deck + 61, z] = "gray"
        plan[x, deck + 62, z] = "yellow"


def _spans(plan, x, z, u, v, length, deck, grade):
    b = abs(v)
    if 0 < u < length and 5.0 <= b <= 10.9:
        phase = round(u) % 8
        y = deck + 34
        plan[x, y, z] = "glass" if 7.0 <= b <= 8.6 and phase in (4, 5) else "gray"
        if b < 6.2 or b > 9.85:
            plan[x, y + 1, z] = "blue"
            for rise in range(2, 5):
                plan[x, y + rise, z] = "blue" if phase in (0, rise, 8 - rise) else "glass"
        plan[x, y + 5, z] = "gray" if b > 6.0 else "blue"
    side_span = -76 <= u < -9.5 or length + 9.5 < u <= length + 76
    if side_span and 6.1 <= b <= 7.3:
        distance = -u if u < 0 else u - length
        top = grade + 4 + round(29 * (1 - (distance - 9) / 68) ** 2)
        plan[x, top, z] = "blue"
        if round(distance) % 6 == 0:
            for y in range(grade + 2, top):
                plan[x, y, z] = "metal"
            plan[x, grade + 1, z] = "blue"


def _ramp(plan, transform, center, base):
    x, z = transform(center, 8.4)
    start_x = x - 1
    top = base + 34
    route = []
    y = base
    for flight in range(5):
        lane = start_x + (flight % 2) * 2
        direction = -1 if flight % 2 == 0 else 1
        start_z = z + (3 if direction < 0 else -4)
        for step in range(7 if flight < 4 else 6):
            y += 1
            at = lane, y, start_z + direction * step
            route.append((at, "stair_n" if direction < 0 else "stair_s"))
        landing = start_z + direction * (7 if flight < 4 else 6)
        for lx in range(start_x, start_x + 3):
            route.append(((lx, y, landing), "gray"))
    for cx in range(x - 5, x + 2):
        for cz in range(z + 2, z + 5):
            for clear in range(base + 1, base + 5):
                plan.pop((cx, clear, cz), None)
    headroom = {(px, y + clearance, pz) for (px, y, pz), _ in route
                for clearance in range(1, 4)}
    for cell in headroom:
        plan.pop(cell, None)
    for cell, material in route:
        plan[cell] = material
    for cx in range(start_x, start_x + 3):
        for cz in range(z - 4, z + 2):
            if (cx, top, cz) not in plan and (cx, top, cz) not in headroom:
                plan[cx, top, cz] = "gray"
            for clear in range(top + 1, top + 4):
                plan.pop((cx, clear, cz), None)
    return route


def _upper_access(world, transform, length, deck):
    x, z = transform(-13, 0)
    start = (x, world.ground(x, z), z)
    ends = {(x, deck + 34, z) for side in (-8, 8) for x, z in (transform(length / 2, side),)}
    pending = deque([start])
    seen = {start}
    while pending and not ends <= seen:
        x, y, z = pending.popleft()
        for dx, dz in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            px, pz = x + dx, z + dz
            if not -13 <= px <= 66 or not -129 <= pz <= 4:
                continue
            for py in (y - 1, y, y + 1):
                cell = px, py, pz
                if cell in seen or not deck - 6 <= py <= deck + 34:
                    continue
                if (world.get(*cell) in {"air", "water"}
                        or any(world.get(px, py + h, pz) != "air" for h in (1, 2))):
                    continue
                seen.add(cell)
                pending.append(cell)
    if not ends <= seen:
        raise ValueError("塔桥主路无法走到两条高层步道")


def _lamps(plan, length, transform, grades, deck):
    lights = set()
    for tower, sign in ((0, -1), (length, 1)):
        for side in (-1, 1):
            for distance in (12, 24, 36, 48):
                u = tower + distance * sign
                x, z = transform(u, 6.7 * side)
                y = grades[round(u)]
                if plan.get((x, y + 1, z)) in {"blue", "metal"}:
                    lights.add((x, y + 2, z))
            x, z = transform(tower + 10.3 * sign, 10.5 * side)
            lights.update((x, deck + h, z) for h in (7, 21, 35)
                          if plan.get((x, deck + h, z)) in {"white", "concrete"})
    plan.update(dict.fromkeys(lights, "light"))
    return lights


def _night(world, transform, deck):
    tx, tz = transform(0, 0)
    for v in (5.2, -5.2, 4, -4):
        for u in (-34, -32, -30, -28):
            x, z = transform(u, v)
            if world.roads.get((x, z)) not in AXIAL:
                continue
            y = world.ground(x, z)
            if all(world.get(x, y + h, z) == "air" for h in (1, 2, 3)):
                return _look((x + .5, y + 2.45, z + .5), (tx + .5, deck + 23, tz + .5))
    raise ValueError("塔桥南跨没有无遮挡的近距离夜景机位")
def _look(eye, target):
    x, y, z = eye
    tx, ty, tz = target
    return (*eye, round(degrees(atan2(tx - x, z - tz)) % 360, 2),
            round(degrees(atan2(ty - y, hypot(tx - x, tz - z))), 2))


def _visible(world, eye, target, plan):
    samples = max(1, ceil(max(abs(a - b) for a, b in zip(eye, target)) * 5))
    for i in range(1, samples + 1):
        p = tuple(floor(a + (b - a) * i / samples) for a, b in zip(eye, target))
        if world.get(*p) != "air":
            return p in plan
    return False


def _shot(world, plan, deck, length, transform, preferred):
    tx, tz = transform(length * 0.43, 0)
    subjects = [(x + .5, deck + y, z + .5)
                for u, v, y in ((0, 9, 28), (0, -9, 45), (length, 10, 46),
                                (length * .5, -8, 35), (length * .5, 8, 37))
                for x, z in (transform(u, v),)]
    cx, cz = preferred
    choices = []
    for x in range(cx - 15, cx + 16):
        for z in range(cz - 15, cz + 16):
            if (x, z) not in world.surface or world.roads.get((x, z)) == "water":
                continue
            y = world.ground(x, z)
            if world.get(x, y, z) == "air" or any(world.get(x, y + h, z) != "air" for h in (1, 2, 3)):
                continue
            eye = x + .5, y + 2.45, z + .5
            hits = sum(_visible(world, eye, subject, plan) for subject in subjects)
            if hits >= 3:
                choices.append((-hits, (x - cx) ** 2 + (z - cz) ** 2, eye))
    if not choices:
        raise ValueError("塔桥南岸缺少可同时看到桥塔和步道的机位")
    return _look(min(choices)[2], (tx + .5, deck + 30, tz + .5))


def polish(world, doors, data):
    """用源桥面作通行基准，在双塔与两侧悬跨上叠加原创体素精修。"""
    length, (dx, dz), transform = _reference(data)
    deck_line = {s: transform(s, 0) for s in range(-48, ceil(length) + 49)}
    if not all(p in world.surface and world.roads.get(p) in AXIAL
               and world.get(p[0], world.ground(*p), p[1]) not in {"air", "water"}
               for p in deck_line.values()):
        raise ValueError("塔桥主通路未形成连续的源桥面")
    grade_line = {s: world.ground(*p) for s, p in deck_line.items()}
    deck = max(grade_line[0], grade_line[round(length)])
    if not 0 < deck < 315:
        raise ValueError("塔桥的桥面超出搭建标高范围")
    protected = _reserved(doors)
    plan = {}
    towers = set()
    for x in range(-65, 105):
        for z in range(-206, 71):
            px, pz = x - SOUTH[0], z - SOUTH[1]
            u, v = px * dx + pz * dz, pz * dx - px * dz
            if abs(v) > 15 or (x, z) not in world.surface:
                continue
            near = u if abs(u) <= abs(u - length) else u - length
            grade = grade_line[max(min(round(u), max(grade_line)), min(grade_line))]
            if abs(near) <= 12 and abs(v) <= 13 and (x, z) not in protected:
                towers.add((x, z))
                foot = world.ground(x, z)
                if abs(v) > 5.35 and foot < grade:
                    for y in range(foot + 1, grade + 1):
                        plan[x, y, z] = "stone"
                _stone_stage(plan, x, z, near, v, deck)
                if 5.95 <= abs(v) <= 10 and 0 < u < length:
                    for y in range(deck + 35, deck + 39):
                        plan.pop((x, y, z), None)
            _spans(plan, x, z, u, v, length, deck, grade)
            if abs(near) <= 1.7 and abs(v) <= 10.3:
                for y in range(deck + 35, deck + 39):
                    plan.pop((x, y, z), None)
    ramp = _ramp(plan, transform, 0, deck)
    lights = _lamps(plan, length, transform, grade_line, deck)
    if any(p in plan for x, z in deck_line.values()
           for p in ((x, world.ground(x, z) + 1, z), (x, world.ground(x, z) + 2, z))):
        raise ValueError("塔桥新桥身侵入主通行线")
    built = set()
    for (x, y, z), material in sorted(plan.items()):
        cell = x, z
        grade = world.ground(x, z)
        if y <= grade or (cell in protected and y <= grade + 4):
            continue
        existing = world.get(x, y, z)
        if existing != "air" and not (cell in towers and existing in {"water", "gray", "light", "black"}):
            continue
        world.paint(x, z, y, y, material)
        built.add((x, y, z))
    if len(built) < 1000 or not all(cell in built for cell, _ in ramp):
        raise ValueError("塔桥保留轮廓或登高步道受阻")
    _upper_access(world, transform, length, deck)
    mx, mz = transform(length / 2, 0)
    result = {"street": _shot(world, plan, deck, length, transform, (-127, 22)),
              "night": _night(world, transform, deck),
              "above": _look((mx + 63, deck + 139, mz - 25), (SOUTH[0], deck + 13, SOUTH[1] - 8)),
              "report": {"towers": 2, "landmark_cells": len(built), "upper_walkways": 2,
                         "ground_route_cells": len(set(deck_line.values())), "bridge_lights": len(lights & built),
                         "stair_cells": sum(kind.startswith("stair_") for _, kind in ramp),
                         "landing_cells": sum(kind == "gray" for _, kind in ramp),
                         "tower_centers": (SOUTH, NORTH), "bridge_deck_height": deck}}
    return result
