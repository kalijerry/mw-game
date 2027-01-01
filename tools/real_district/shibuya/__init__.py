"""Stage three authored interiors and verify the JP Shibuya walking route."""

from collections import deque
from math import ceil

from .furnishings import furnish

DIRECTIONS = ((1, 0), (0, 1), (-1, 0), (0, -1))
SURFACES = {"walk", "crossing", "plaza"}
STAIRS = {(1, 0): "stair_e", (0, 1): "stair_s", (-1, 0): "stair_w", (0, -1): "stair_n"}
ROOMS = (("街角纸铺", "yellow"), ("沿街工艺店", "blue"), ("公共阅览室", "red"))
FASCIAS = {"yellow": (-2, -1, 0), "blue": (-2, 0, 2), "red": (-1, 0, 1)}


def _join(*paths):
    result = []
    for path in paths:
        result.extend(path[1:] if result and result[-1] == path[0] else path)
    return result


def _walk(start, targets, allowed, get):
    """Find a two-block-clear walking path, using half-steps for any rise."""
    queue, previous = deque([start]), {start: None}
    while queue:
        cell = queue.popleft()
        if cell in targets:
            path = []
            while cell is not None:
                path.append(cell)
                cell = previous[cell]
            return path[::-1]
        x, y, z = cell
        for dx, dz in DIRECTIONS:
            nx, nz = x + dx, z + dz
            if (nx, nz) not in allowed:
                continue
            for ny in (y, y + 1, y - 1):
                neighbor = (nx, ny, nz)
                if neighbor in previous or get(nx, ny - 1, nz) == "air":
                    continue
                if get(nx, ny, nz) != "air" or get(nx, ny + 1, nz) != "air":
                    continue
                if ny > y and (get(nx, y, nz) != STAIRS[dx, dz] or get(x, y + 2, z) != "air"):
                    continue
                if ny < y and (get(x, y - 1, z) != STAIRS[-dx, -dz] or get(nx, ny + 2, nz) != "air"):
                    continue
                previous[neighbor] = cell
                queue.append(neighbor)
    return []


def _distance(a, b):
    return abs(a[0] - b[0]) + abs(a[-1] - b[-1])


def _street(world):
    walk = {cell for cell, kind in world.roads.items()
            if kind in SURFACES and max(map(abs, cell)) <= 100}
    plaza = {cell for cell in walk if world.roads[cell] == "plaza"}
    crossing = {cell for cell in walk
                if world.roads[cell] == "crossing" and max(map(abs, cell)) <= 48}

    lanes = walk - crossing
    mouths = {cell for cell in crossing
              if any((cell[0] + dx, cell[1] + dz) in lanes for dx, dz in DIRECTIONS)}

    def feet(cell):
        x, z = cell
        return x, world.ground(x, z) + 1, z

    def clear(cell):
        x, y, z = feet(cell)
        return world.get(x, y, z) == world.get(x, y + 1, z) == "air"

    # Use the station-side opening near the scramble, then traverse crossing cells.
    for entry in sorted((cell for cell in mouths if clear(cell)), key=lambda cell: (_distance(cell, (0, 0)), cell)):
        starts = {feet(cell) for cell in plaza if _distance(cell, entry) <= 32 and clear(cell)}
        approach = _walk(feet(entry), starts, lanes | {entry}, world.get)
        if not approach:
            continue
        side = approach[-1]
        exits = {feet(cell) for cell in mouths
                 if min(abs(cell[0] - entry[0]), abs(cell[1] - entry[1])) >= 5
                 and (cell[0] - entry[0]) * (side[0] - entry[0]) <= 0
                 and (cell[1] - entry[1]) * (side[2] - entry[1]) <= 0}
        across = _walk(feet(entry), exits, crossing, world.get)
        if across:
            return walk, approach[::-1], across
    raise ValueError("站前广场与斜向过街带之间缺少连续步行路线")


def _entrance(entry):
    return entry["x"], entry["y"], entry["z"]


def _local_get(world, changes):
    def get(x, y, z):
        cell = (x, y, z)
        if cell in changes:
            return changes[cell]
        return world.get(x, y, z)
    return get


def _interior(world, entry, accent):
    x, y, z = _entrance(entry)
    dx, dz = entry["dx"], entry["dz"]
    room, stairs = set(map(tuple, entry["interior"])), set(map(tuple, entry.get("stairs", ())))
    protected = set(map(tuple, entry.get("path", ()))) | stairs
    changes = {}
    for lateral in (-1, 0, 1):
        xx, zz = x + lateral * dz, z - lateral * dx
        changes[xx, y - 1, zz] = "pavement"
        changes[xx, y, zz] = changes[xx, y + 1, zz] = "air"
        changes[xx, y + 2, zz] = accent if lateral else "light"
    x0, z0, x1, z1 = entry["bounds"]
    for lateral in FASCIAS[accent]:
        cell = (x + lateral * dz, y + 3, z - lateral * dx)
        if x0 <= cell[0] <= x1 and z0 <= cell[2] <= z1 and world.get(*cell) not in {"air", "glass"}:
            changes[cell] = accent
    for xx, zz in sorted(room - protected, key=lambda cell: (_distance(cell, (x, z)), cell)):
        if _distance((xx, zz), (x, z)) < 4:
            continue
        if all((xx + ax, zz + az) in room for ax, az in DIRECTIONS):
            continue
        if world.get(xx, y, zz) == "air":
            changes[xx, y, zz] = "metal" if accent == "blue" else "wood"
            changes[xx, y + 2, zz] = "light"
            break
    return changes


def _steps(entry):
    xs, zs = zip(*entry["stairs"])
    along_x = max(xs) - min(xs) > max(zs) - min(zs)
    axis, side = (xs, zs) if along_x else (zs, xs)
    levels = list(range(min(axis), max(axis) + 1))
    lanes = sorted(set(side))
    lower, upper = entry["floor_y"][:2]
    if len(lanes) != 2 or not 0 < upper - lower <= len(levels):
        return
    for order in (levels, levels[::-1]):
        sign = 1 if order[0] < order[-1] else -1
        stair = STAIRS[(sign, 0) if along_x else (0, sign)]
        for run, landing in (lanes, lanes[::-1]):
            changes = {}
            for index, tile in enumerate(order):
                for lane in (run, landing):
                    x, z = (tile, lane) if along_x else (lane, tile)
                    if (x, z) not in entry["stairs"]:
                        break
                    if lane == landing:
                        changes[x, upper, z] = "wood"
                    else:
                        rise = max(0, index + 1 - len(levels) + upper - lower)
                        for y in range(lower + 1, lower + rise):
                            changes[x, y, z] = "wood"
                        if rise:
                            changes[x, lower + rise, z] = stair
                else:
                    continue
                break
            else:
                yield changes


def _view(world, entry, crossing, changes):
    upper = entry["floor_y"][1] + 1
    room = set(map(tuple, entry["interior"]))
    candidates = sorted(room, key=lambda cell: (_distance(cell, crossing), cell))
    for x, z in candidates:
        for dx, dz in DIRECTIONS:
            wall = (x + dx, z + dz)
            if wall in room:
                continue
            if (crossing[0] - x) * dx + (crossing[2] - z) * dz <= 0:
                continue
            x0, z0, x1, z1 = entry["bounds"]
            window = {(wall[0] + offset * dz, y, wall[1] + offset * dx)
                      for offset in range(-2, 3) for y in (upper, upper + 1)}
            patch = {cell: "glass" for cell in window if x0 <= cell[0] <= x1 and z0 <= cell[2] <= z1
                     and cell[::2] not in room and world.get(*cell) != "air"}
            get = _local_get(world, changes | patch)
            if get(x, upper - 1, z) == "air" or get(x, upper, z) != "air" or get(x, upper + 1, z) != "air":
                continue
            eye = x + 0.5, upper + 1.5, z + 0.5
            target = crossing[0] + 0.5, crossing[1] + 0.1, crossing[2] + 0.5
            delta = tuple(b - a for a, b in zip(eye, target))
            samples = ceil(max(map(abs, delta)) * 3)
            # Integer voxel coordinates are floored, including positions west and north of origin.
            ray = {tuple(int((a + d * t / samples) // 1) for a, d in zip(eye, delta))
                   for t in range(1, samples)}
            if ray.intersection(patch) and all(get(*cell) in {"air", "glass"} for cell in ray):
                yield (x, upper, z), patch


def design(world, entrances):
    """Return an edit patch and walking-route JSON data from the unedited base."""
    from tools.real_district import edits

    street, approach, crossing = _street(world)
    route = _join(approach, crossing)
    waypoints = [{"name": "站前广场", "position": list(route[0])},
                 {"name": "斜向过街带", "position": list(crossing[-1])}]
    selected, changes, objects, visit = {}, [], [], {}
    for index in (2, 0, 1):
        name, accent = ROOMS[index]
        public = index == 2
        for entry in sorted(entrances, key=lambda row: (_distance(_entrance(row), crossing[-1]), row["id"])):
            door = _entrance(entry)
            if entry["id"] in selected or _distance(door, crossing[-1]) > 90:
                continue
            if public and (len(entry["floor_y"]) < 2 or not entry.get("stairs")):
                continue
            x, y, z = door
            dx, dz = entry["dx"], entry["dz"]
            setback = {(x + distance * dx + side * dz, z + distance * dz - side * dx)
                       for distance in range(1, 6) for side in (-1, 0, 1)}
            outside = setback - {cell for cell in setback if world.roads.get(cell) == "road"}
            local = _interior(world, entry, accent)
            street_path = _walk(route[-1], {door}, street | outside | {(x, z)}, _local_get(world, local))
            if not street_path:
                continue
            room = set(map(tuple, entry["interior"])) | {(x, z)}
            if public:
                room_path = []
                for steps in _steps(entry):
                    for lookout, window in _view(world, entry, crossing[len(crossing) // 2], local | steps):
                        candidate = local | steps | window
                        room_path = _walk(door, {lookout}, room, _local_get(world, candidate))
                        if room_path:
                            local = candidate
                            break
                    if room_path:
                        break
            else:
                stops = {(xx, y, zz) for xx, zz in room if _distance((xx, zz), door) >= 5}
                room_path = _walk(door, stops, room, _local_get(world, local))
            if room_path:
                break
        else:
            raise ValueError(f"过街带附近未找到可通行的样板建筑：{name}")
        selected[entry["id"]] = entry
        visit[index] = name, entry["id"], street_path, room_path
        old = {cell: world.get(*cell) for cell in local}
        x0, z0, x1, z1 = entry["bounds"]
        bounds = entry.get("object_bounds", [x0, y - 1, z0, x1, max(cell[1] for cell in local), z1])
        obj = dict(id=entry["id"], bounds=bounds)
        obj.update({key: entry[key] for key in ("persistent_id", "geometry", "anchor") if key in entry})
        patch = edits.diff(getattr(world, "version", "JP-shibuya"), old, local, [obj])
        changes.extend(patch["changes"])
        objects.append(obj)
    get = _local_get(world, {tuple(row["cell"]): row["after"] for row in changes})
    walkable = street | {cell[::2] for _, _, footpath, _ in visit.values() for cell in footpath}
    for index in range(len(ROOMS)):
        name, building, _, room_path = visit[index]
        waypoints.append({"name": name + "入口", "position": list(room_path[0]), "building": building})
        waypoints.append({"name": "二层观察点" if index == 2 else name + "室内",
                          "position": list(room_path[-1]), "building": building})
        connection = _walk(route[-1], {room_path[0]}, walkable, get)
        if not connection:
            raise ValueError(f"样板入口之间缺少连续步行路线：{name}")
        route = _join(route, connection, room_path, room_path[::-1])
    marker = next((cell for cell in visit[2][2] if world.roads.get(cell[::2]) == "walk"), crossing[-1])
    mx, my, mz = marker
    marker_cell = (mx, my - 1, mz)
    old = {marker_cell: world.get(*marker_cell)}
    marker_patch = edits.diff(getattr(world, "version", "JP-shibuya"), old, {marker_cell: "blue"})
    changes.extend(marker_patch["changes"])
    waypoints.append({"name": "过街返程路标", "position": list(marker)})
    route = _join(route, visit[2][2][::-1], crossing[::-1], approach[::-1])
    waypoints.append({"name": "返回站前广场", "position": list(route[-1])})
    version = getattr(world, "version", "JP-shibuya")
    for obj in objects:
        fixtures = furnish(selected[obj["id"]], route, get)
        before = {cell: world.get(*cell) for cell in fixtures}
        changes.extend(edits.diff(version, before, fixtures, [obj])["changes"])
    patch = dict(schema=edits.SCHEMA, base_version=version, changes=changes, objects=objects, conflicts=[])
    return patch, dict(area="JP-Shibuya", spawn=list(route[0]), path=route,
                       waypoints=waypoints, buildings=[visit[index][1] for index in range(len(ROOMS))],
                       interiors="推定布局与原创陈设")
