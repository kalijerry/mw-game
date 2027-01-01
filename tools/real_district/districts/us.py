"""US 苏豪区的铸铁立面、陈列橱窗和街道机位。"""

from math import atan2, ceil, degrees, floor, hypot

NAME = "纽约苏豪区"
CENTER = (40.7237, -73.9983)
# 地址点转为本区米制近似格。最终立面从真实轮廓与街面相接处确定。
LANDMARKS = (
    ("101 Spring", (-91, 20), 5, "gray", "blue"),
    ("72 Greene", (-188, 48), 6, "white", "red"),
    ("488 Broadway", (-102, 209), 4, "gray", "gray"),
)
WALK = {"walk", "road", "crossing", "plaza"}
NEIGHBORS = ((1, 0), (-1, 0), (0, 1), (0, -1))


def _edges(ring):
    return tuple((a, b) for a, b in zip(ring, (*ring[1:], ring[0])) if a != b)


def _inside(point, edges):
    x, z = point
    return bool(sum((a[1] > z) != (b[1] > z) and
                    x < a[0] + (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1])
                    for a, b in edges) % 2)


def _projection(point, a, b):
    x, z = point
    dx, dz = b[0] - a[0], b[1] - a[1]
    span = hypot(dx, dz)
    along = min(span, max(0, ((x - a[0]) * dx + (z - a[1]) * dz) / span))
    return hypot(x - a[0] - dx * along / span, z - a[1] - dz * along / span), along


def _pick(anchor, buildings, used):
    options = []
    for building in buildings:
        if building["id"] in used or not building["ring"]:
            continue
        edges = _edges(building["ring"])
        if not edges:
            continue
        gap = 0 if _inside(anchor, edges) else min(_projection(anchor, a, b)[0] for a, b in edges)
        if gap <= 5:
            options.append((gap, building["id"], edges))
    return min(options, default=None)


def _protected(doors):
    return {(door["x"] + step * door["dx"] + lane * door["dz"],
             door["z"] + step * door["dz"] - lane * door["dx"])
            for door in doors for step in range(-2, 5) for lane in (-1, 0, 1)}


def _footprint(world, bounds, edges):
    x0, z0, x1, z1 = bounds
    return {(x, z) for x in range(x0, x1 + 1) for z in range(z0, z1 + 1)
            if _inside((x + 0.5, z + 0.5), edges) and (x, z) in world.surface and (x, z) not in world.roads}


def _fronts(world, entry, edges):
    footprint = _footprint(world, entry["bounds"], edges)
    y = entry["floor_y"][0]
    for x, z in sorted(footprint):
        for dx, dz in NEIGHBORS:
            if (x + dx, z + dz) in footprint or world.get(x + dx, y + 1, z + dz) != "air":
                continue
            if any(world.roads.get((x + d * dx, z + d * dz)) in WALK for d in range(1, 6)):
                gap, along = min(_projection((x + 0.5, z + 0.5), a, b) for a, b in edges)
                if gap < 1.1:
                    yield x, z, round(along)
                    break


def _shell(world, edges, anchor):
    xs, zs = zip(*(a for a, _ in edges))
    bounds = [floor(min(xs)), floor(min(zs)), ceil(max(xs)), ceil(max(zs))]
    footprint = _footprint(world, bounds, edges)
    room = {(x, z) for x, z in footprint if all((x + dx, z + dz) in footprint for dx, dz in NEIGHBORS)}
    if not room:
        return None
    x, z = min(room, key=lambda cell: (hypot(cell[0] - anchor[0], cell[1] - anchor[1]), cell))
    local = world.ground(x, z)
    floors = [y for y in range(max(1, local - 3), min(383, local + 55))
              if world.get(x, y, z) != "air" and world.get(x, y + 1, z) == "air"
              and (y == local or world.get(x, y - 1, z) == "air")]
    if len(floors) < 2:
        return None
    bottom, roof = floors[0], floors[-1]
    profile = dict(bounds=bounds, floor_y=floors[:-1], interior=room,
                   object_bounds=[bounds[0], bottom, bounds[1], bounds[2], roof + 1, bounds[3]])
    return profile, footprint


def _shop_entry(world, profile, footprint, anchor, protected):
    y = profile["floor_y"][0] + 1
    room = profile["interior"]

    def stand(cell):
        x, z = cell
        return (cell in world.surface and world.get(x, y - 1, z) not in {"air", "water"}
                and world.get(x, y, z) == world.get(x, y + 1, z) == "air")

    openings = []
    for x, z in sorted(footprint - room - protected):
        for dx, dz in NEIGHBORS:
            inside = [(x - step * dx, z - step * dz) for step in (1, 2)]
            outside = [(x + step * dx, z + step * dz) for step in (1, 2, 3)]
            if not all(cell in room and stand(cell) for cell in inside):
                continue
            if not all(cell not in footprint and stand(cell) for cell in outside):
                continue
            if any(world.roads.get(cell) in {"road", "water", "rail"} for cell in outside):
                continue
            if not any(world.roads.get(cell) == "walk" for cell in outside):
                continue
            if world.get(x, y - 1, z) in {"air", "water"}:
                continue
            openings.append((hypot(x - anchor[0], z - anchor[1]), x, z, dx, dz, inside))
    if not openings:
        return None
    _, x, z, dx, dz, path = min(openings)
    world.paint(x, z, y, y + 1, "air")
    return dict(profile, x=x, y=y, z=z, dx=dx, dz=dz, path=path)


def _facade(world, entry, edges, period, iron, shop, protected):
    changed = 0
    roof = entry["object_bounds"][4] - 1
    levels = [*entry["floor_y"], roof]
    for x, z, along in _fronts(world, entry, edges):
        phase = along % period
        for story, (floor, ceiling) in enumerate(zip(levels, levels[1:])):
            for y in range(floor, ceiling):
                if (x, z) in protected and y <= levels[0] + 3:
                    continue
                before = world.get(x, y, z)
                if before in {"air", "water", "light"}:
                    continue
                height = y - floor
                if height == 0:
                    material = iron
                elif phase == 0:
                    material = "metal" if iron == "gray" else iron
                elif story == 0 and y == ceiling - 1:
                    material = shop
                elif height < ceiling - floor - 1 or phase in (period // 2 - 1, period // 2):
                    material = "glass"
                else:
                    material = iron
                if material != before:
                    world.paint(x, z, y, y, material)
                    changed += 1
    return changed


def _display(world, entry, protected, accent):
    x, y, z = entry["x"], entry["y"], entry["z"]
    room = set(map(tuple, entry["interior"]))
    blocked = protected | set(map(tuple, entry.get("stairs", ()))) | set(map(tuple, entry.get("path", ())))
    available = room - blocked
    for xx, zz in sorted(available, key=lambda cell: (hypot(cell[0] - x, cell[1] - z), cell)):
        if not 4 <= hypot(xx - x, zz - z) <= 10:
            continue
        for dx, dz in ((1, 0), (0, 1)):
            row = [(xx + i * dx, zz + i * dz) for i in range(3)]
            if not all(cell in available for cell in row):
                continue
            if not any((xx + ax, zz + az) not in room for ax, az in NEIGHBORS):
                continue
            if not all(world.get(a, y - 1, b) != "air" and world.get(a, y, b) == "air" and
                       world.get(a, y + 1, b) == "air" for a, b in row):
                continue
            for i, (a, b) in enumerate(row):
                world.paint(a, b, y, y, "wood" if i != 1 else accent)
            a, b = row[-1]
            world.paint(a, b, y + 1, y + 1, "light")
            return 4
    return 0


def _camera(position, target):
    x, y, z = position
    dx, dy, dz = (b - a for a, b in zip(position, target))
    return x, y, z, round(degrees(atan2(dx, -dz)), 2), round(degrees(atan2(dy, hypot(dx, dz))), 2)


def _street_camera(world, entry):
    x, y, z, dx, dz = (entry[k] for k in ("x", "y", "z", "dx", "dz"))
    goal = x + 25 * dx + 7 * dz, z + 25 * dz - 7 * dx
    candidates = [cell for cell in world.surface if world.roads.get(cell) in WALK
                  and hypot(cell[0] - goal[0], cell[1] - goal[1]) < 12
                  and all(world.get(cell[0], world.ground(*cell) + h, cell[1]) == "air" for h in (1, 2))]
    xx, zz = min(candidates, key=lambda cell: (hypot(cell[0] - goal[0], cell[1] - goal[1]), cell)) if candidates else (x + dx, z + dz)
    floor_y = world.ground(xx, zz) if (xx, zz) in world.surface else y - 1
    return _camera((xx + 0.5, floor_y + 2.55, zz + 0.5), (x - 2 * dx + 2 * dz, y + 8, z - 2 * dz - 2 * dx))


def polish(world, doors, data):
    """匹配真实轮廓后精修铸铁立面，并在门外取可复拍机位。"""
    by_id = {door["id"]: door for door in doors}
    protected = _protected(doors)
    used = set()
    report = {}
    views = []
    for name, anchor, spacing, iron, trim in LANDMARKS:
        match = _pick(anchor, data["buildings"], used)
        if not match:
            report[name] = {"status": "轮廓缺失"}
            continue
        _, object_id, edges = match
        used.add(object_id)
        entry = by_id.get(object_id)
        if entry:
            profile = entry
        else:
            shell = _shell(world, edges, anchor)
            if not shell:
                report[name] = {"id": object_id, "status": "缺少可用外壳"}
                continue
            profile, footprint = shell
            entry = _shop_entry(world, profile, footprint, anchor, protected)
        if entry:
            protected.update(_protected([entry]))
        facade = _facade(world, profile, edges, spacing, iron, trim, protected)
        display = _display(world, entry, protected, trim) if facade and entry else 0
        door = (entry["x"], entry["y"], entry["z"]) if entry else None
        report[name] = dict(id=object_id, facade=facade, display=display, entry=door)
        if facade and entry:
            report[name]["approach"] = (door[0] + 2 * entry["dx"], door[1], door[2] + 2 * entry["dz"])
            report[name]["inside"] = (door[0] - 2 * entry["dx"], door[1], door[2] - 2 * entry["dz"])
            views.append(entry)
    if not views:
        raise ValueError(f"裁区内没有可复核的铸铁立面：{report}")
    primary = views[0]
    y = primary["y"]
    return {
        "street": _street_camera(world, primary),
        "above": _camera((-126, y + 53, 42), (-91, y + 10, 20)),
        "report": report,
    }
