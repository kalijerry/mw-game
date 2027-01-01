"""以设施和植被点位生成可通行的街道布置。"""
import json
from functools import lru_cache
from math import floor, isfinite

WALK = {"walk", "plaza"}
TRAVEL = {"road", "crossing"}
BEARINGS = ((0, -1), (1, 0), (0, 1), (-1, 0))
ALIASES = {
    "street_lamp": "lamp", "street_light": "lamp", "streetlight": "lamp", "lamp": "lamp",
    "traffic_light": "signal", "traffic_signal": "signal", "signal": "signal",
    "guardrail": "rail", "guard_rail": "rail", "railing": "rail", "rail": "rail",
    "bollard": "bollard", "bench": "bench", "tree": "tree", "shrub": "shrub",
    "light": "lamp", "4200": "lamp", "4900": "signal", "8160": "bench", "2000": "rail",
    "solitaryvegetationobject": "tree",
}
OFFSETS = sorted(((dx, dz) for dx in range(-3, 4) for dz in range(-3, 4)
                  if dx * dx + dz * dz <= 9), key=lambda d: (d[0] ** 2 + d[1] ** 2, d))
NEARBY = sorted(((dx, dz) for dx in range(-6, 7) for dz in range(-6, 7)
                 if 0 < abs(dx) + abs(dz) <= 6),
                key=lambda d: (d[0] ** 2 + d[1] ** 2, d))


def _building_mask(buildings):
    buckets = {}
    for building in buildings:
        ring = building["ring"]
        if len(ring) < 3:
            continue
        xs, zs = zip(*ring)
        edges = tuple(zip(ring, [*ring[1:], ring[0]]))
        for bx in range(floor(min(xs) / 16), floor(max(xs) / 16) + 1):
            for bz in range(floor(min(zs) / 16), floor(max(zs) / 16) + 1):
                buckets.setdefault((bx, bz), []).append(edges)

    @lru_cache(None)
    def inside(x, z):
        px, pz = x + 0.5, z + 0.5
        return any(sum(min(az, bz) <= pz < max(az, bz)
                       and px < ax + (bx - ax) * (pz - az) / (bz - az)
                       for (ax, az), (bx, bz) in edges) % 2
                   for edges in buckets.get((x // 16, z // 16), ()))

    return inside


def _heading(roads, x, z, direction):
    if isinstance(direction, (int, float)) and isfinite(direction):
        return BEARINGS[floor((direction + 45) / 90) % 4], False
    if isinstance(direction, str) and direction.lower() in ("n", "e", "s", "w"):
        return BEARINGS["nesw".index(direction.lower())], False
    for dx, dz in NEARBY:
        if roads.get((x + dx, z + dz)) in TRAVEL:
            if abs(dx) >= abs(dz):
                return (1 if dx > 0 else -1, 0), True
            return (0, 1 if dz > 0 else -1), True
    return BEARINGS[0], True


def _form(world, kind, x, z, dx, dz):
    y = world.ground(x, z)
    if kind == "lamp":
        return [(x, z, y + 1, y + 5, "metal"),
                (x + dx, z + dz, y + 5, y + 5, "light")]
    if kind == "signal":
        return [(x, z, y + 1, y + 5, "metal"),
                (x + dx, z + dz, y + 5, y + 5, "red"),
                (x + dx, z + dz, y + 4, y + 4, "yellow")]
    if kind in {"rail", "bench"}:
        form = []
        for step in (-1, 0, 1):
            px, pz = x - step * dz, z + step * dx
            if not world.low <= px < world.high or not world.low <= pz < world.high:
                return []
            ground = world.ground(px, pz)
            if abs(ground - y) > 1:
                return []
            material = "metal" if kind == "rail" else "wood"
            form.append((px, pz, ground + 1, ground + 1, material))
        return form
    if kind == "tree":
        form = [(x, z, y + 1, y + 6, "wood")]
        for dx in range(-2, 3):
            for dz in range(-2, 3):
                radius = abs(dx) + abs(dz)
                if 0 < radius <= 3:
                    form.append((x + dx, z + dz, y + 5, y + (7 if radius < 3 else 6), "leaves"))
        return [*form, (x, z, y + 7, y + 8, "leaves")]
    return [(x, z, y + 1, y + 1, "leaves" if kind == "shrub" else "metal")]


def _walks_around(world, bases):
    walk_bases = {cell for cell in bases if world.roads.get(cell) in WALK}
    if not walk_bases:
        return True
    x_values, z_values = zip(*walk_bases)
    left, right = min(x_values) - 3, max(x_values) + 3
    top, bottom = min(z_values) - 3, max(z_values) + 3

    def neighbors(cell):
        x, z = cell
        y = world.ground(x, z)
        for dx, dz in BEARINGS:
            other = x + dx, z + dz
            if (left <= other[0] <= right and top <= other[1] <= bottom
                    and other not in bases and world.roads.get(other) in WALK):
                ground = world.ground(*other)
                if abs(ground - y) <= 1 and world.get(other[0], ground + 1, other[1]) == "air":
                    yield other

    approaches = {other for cell in walk_bases for other in neighbors(cell)}
    if not approaches:
        return False
    pending = [min(approaches)]
    visited = set(pending)
    while pending and not approaches <= visited:
        for other in neighbors(pending.pop()):
            if other not in visited:
                pending.append(other)
                visited.add(other)
    return approaches <= visited


def _obstruction(world, kind, form, protected, inside):
    if not form:
        return "grade"
    bases = set()
    for x, z, bottom, top, _ in form:
        cell = x, z
        if not world.low <= x < world.high or not world.low <= z < world.high:
            return "bounds"
        ground = world.ground(x, z)
        road = world.roads.get(cell)
        if bottom <= ground or top > 383:
            return "grade"
        if bottom == ground + 1:
            if world.get(x, ground, z) == "air":
                return "support"
            bases.add(cell)
        if cell in protected and bottom <= ground + 3:
            return "entrance"
        if road in TRAVEL and bottom <= ground + 3:
            return "travel"
        if road is None and inside(x, z):
            return "building"
        if any(world.get(x, y, z) != "air" for y in range(bottom, top + 1)):
            return "occupied"
    for x, z in bases:
        cell = x, z
        road = world.roads.get(cell)
        if kind == "rail" and (road != "walk" or
                               not any(world.roads.get((x + dx, z + dz)) == "road"
                                       for dx, dz in BEARINGS) or
                               any(world.roads.get((x + dx, z + dz)) == "crossing"
                                   for dx, dz in OFFSETS if abs(dx) + abs(dz) <= 2)):
            return "curb"
    return None if _walks_around(world, bases) else "sidewalk"


def _protected(entrances):
    cells = set()
    for entry in entrances:
        cells.update(map(tuple, entry["stairs"]))
        cells.update(map(tuple, entry.get("path", ())))
        x, z, dx, dz = (entry[key] for key in ("x", "z", "dx", "dz"))
        cells.update((x + depth * dx - width * dz, z + depth * dz + width * dx)
                     for depth in range(-1, 7) for width in (-1, 0, 1))
    return cells


def _fallback(world, points):
    if any(abs(point["x"]) <= 40 and abs(point["z"]) <= 40 for point in points):
        return []
    crossings = {(x, z) for (x, z), kind in world.roads.items()
                 if kind == "crossing" and x * x + z * z <= 32 ** 2}
    if not crossings:
        return []
    corners = {}
    for x, z in world.roads:
        if world.roads[x, z] not in WALK or not 10 ** 2 <= x * x + z * z <= 40 ** 2:
            continue
        if not any((x + dx, z + dz) in crossings for dx, dz in NEARBY):
            continue
        quadrant = (x >= 0, z >= 0)
        score = ((abs(x) - 17) ** 2 + (abs(z) - 17) ** 2, x, z)
        if quadrant not in corners or score < corners[quadrant]:
            corners[quadrant] = score
    return [dict(id=f"inferred:crossing_lamp:{int(east)}{int(south)}",
                 kind="lamp", x=x, z=z, source="derived_crossing")
            for (east, south), (_, x, z) in sorted(corners.items())]


def generate(world, data, entrances):
    """绘制设施并报告保留、移位、跳过和待核对项。"""
    furniture = data.get("furniture", [])
    points = [*furniture, *data.get("vegetation", []), *_fallback(world, furniture)]
    removed = set(data.get("removed_furniture", []))
    protected = _protected(entrances)
    inside = _building_mask(data.get("buildings", []))
    result = {status: [] for status in ("placed", "adjusted", "skipped", "unknown")}
    seen = set()
    for point in sorted(points, key=lambda p: (p.get("source") == "derived_crossing", p["id"],
                                              json.dumps(p, sort_keys=True, ensure_ascii=False))):
        key = point["id"]
        if key in seen:
            continue
        seen.add(key)
        if key in removed:
            result["skipped"].append(dict(point, reason="manual_removal"))
            continue
        raw = point.get("kind", "")
        kind = ALIASES.get(str(raw).casefold().replace("-", "_").replace(" ", "_"))
        if kind is None:
            result["unknown"].append(point)
            continue
        direction = point.get("direction", point.get("orientation"))
        source_x, source_z = (floor(point[axis]) for axis in ("x", "z"))
        if not all(world.low <= value < world.high for value in (source_x, source_z)):
            result["skipped"].append(dict(point, reason="bounds"))
            continue
        first_obstruction = None
        for offset_x, offset_z in OFFSETS:
            x, z = source_x + offset_x, source_z + offset_z
            if not world.low <= min(x, z) or max(x, z) >= world.high:
                obstruction = "bounds"
            else:
                (dx, dz), inferred = _heading(world.roads, x, z, direction)
                form = _form(world, kind, x, z, dx, dz)
                obstruction = _obstruction(world, kind, form, protected, inside)
            if obstruction:
                first_obstruction = first_obstruction or obstruction
                continue
            for px, pz, bottom, top, material in form:
                world.paint(px, pz, bottom, top, material)
            placed = dict(point, x=x, z=z, source_x=point["x"], source_z=point["z"],
                          material_kind=kind, dx=dx, dz=dz, heading_inferred=inferred)
            result["placed"].append(placed)
            if first_obstruction:
                result["adjusted"].append(dict(placed, reason=first_obstruction))
            break
        else:
            result["skipped"].append(dict(point, reason=first_obstruction))
    return result
