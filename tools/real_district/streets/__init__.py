"""Interpolate terrain and lay out roads in local-metre block columns."""

from collections import deque
from heapq import heapify, heappop, heappush
from math import ceil, floor, hypot
from statistics import median

BASE_HEIGHT = 48
MATERIAL = {"road": "asphalt", "walk": "pavement", "plaza": "pavement", "crossing": "asphalt"}
SAMPLE_VERSION = "JP-13113-2025-v5"
SAMPLE_LAYOUT = {
    "plaza": [(17, 13), (44, 16), (46, 37), (20, 39), (10, 33), (8, 23)],
    "crossings": [((-19, -16), (17, 17), 5), ((-24, 13), (24, -11), 4)],
}


def _adjacent(cell):
    x, z = cell
    return ((x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1))


def _raster(ring, low, high):
    if len(ring) < 3:
        return
    edges = list(zip(ring, ring[1:] + ring[:1]))
    first = max(low, ceil(min(z for _, z in ring) - 0.5))
    last = min(high, ceil(max(z for _, z in ring) - 0.5))
    for z in range(first, last):
        sample = z + 0.5
        hits = sorted(a + (b - a) * (sample - c) / (d - c)
                      for (a, c), (b, d) in edges if min(c, d) <= sample < max(c, d))
        for left, right in zip(hits[::2], hits[1::2]):
            for x in range(max(low, ceil(left - 0.5)), min(high, ceil(right - 0.5))):
                yield x, z


def _terrain(triangles, low, high):
    heights = {}
    for (ax, az, ay), (bx, bz, by), (cx, cz, cy) in triangles:
        det = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
        if abs(det) < 1e-9:
            continue
        x0 = max(low, ceil(min(ax, bx, cx) - 0.5000001))
        x1 = min(high - 1, floor(max(ax, bx, cx) - 0.4999999))
        z0 = max(low, ceil(min(az, bz, cz) - 0.5000001))
        z1 = min(high - 1, floor(max(az, bz, cz) - 0.4999999))
        for z in range(z0, z1 + 1):
            pz = z + 0.5 - cz
            for x in range(x0, x1 + 1):
                px = x + 0.5 - cx
                a = ((bz - cz) * px + (cx - bx) * pz) / det
                b = ((cz - az) * px + (ax - cx) * pz) / det
                c = 1 - a - b
                if min(a, b, c) >= -1e-8:
                    height = BASE_HEIGHT + round(a * ay + b * by + c * cy)
                    heights[x, z] = min(height, heights.get((x, z), height))

    gaps = {(x, z) for z in range(low, high) for x in range(low, high) if (x, z) not in heights}
    if not heights or len(gaps) > (high - low) ** 2 * 0.05:
        raise ValueError(f"terrain triangle coverage leaves {len(gaps)} unsampled columns")
    gap_count = len(gaps)
    frontier = deque(sorted(cell for cell in gaps if any(n in heights for n in _adjacent(cell))))
    while frontier:
        cell = frontier.popleft()
        if cell not in gaps:
            continue
        neighbours = _adjacent(cell)
        heights[cell] = round(median(heights[n] for n in neighbours if n in heights))
        gaps.remove(cell)
        frontier.extend(n for n in neighbours if n in gaps)
    return heights, gap_count


def _crossing(start, finish, width, low, high):
    ax, az = start
    dx, dz = finish[0] - ax, finish[1] - az
    length = hypot(dx, dz)
    if not length or width <= 0:
        raise ValueError("crossing endpoints and width must define a surface")
    ux, uz = dx / length, dz / length
    margin = ceil(width / 2) + 2
    for z in range(max(low, floor(min(az, finish[1])) - margin),
                   min(high, ceil(max(az, finish[1])) + margin)):
        for x in range(max(low, floor(min(ax, finish[0])) - margin),
                       min(high, ceil(max(ax, finish[0])) + margin)):
            rx, rz = x + 0.5 - ax, z + 0.5 - az
            along = rx * ux + rz * uz
            if -1 <= along <= length + 1 and abs(rz * ux - rx * uz) <= width / 2:
                yield (x, z), along


def _grade(heights, roads, flat):
    """Retain the terrain except where a walking surface has an abrupt grade."""
    for cell, level in flat.items():
        heights[cell] = level
    # Raise shallow-sided cuts next to an authored level crossing, then
    # lower steep walls elsewhere using the lowest applicable road elevation.
    for sign in (-1, 1):
        frontier = [(-level, cell) for cell, level in flat.items()] if sign < 0 else [
            (heights[cell], cell) for cell in roads
            if any(n in roads and heights[n] > heights[cell] + 1 for n in _adjacent(cell))
        ]
        heapify(frontier)
        while frontier:
            level, cell = heappop(frontier)
            if sign * heights[cell] != level:
                continue
            for neighbour in _adjacent(cell):
                if neighbour in roads and neighbour not in flat and sign * heights[neighbour] > level + 1:
                    heights[neighbour] = sign * (level + 1)
                    heappush(frontier, (level + 1, neighbour))


def generate(world, data):
    low, high = world.low, world.high
    heights, gaps = _terrain(data["terrain"], low, high)
    footprints = {cell for obj in data.get("buildings", []) for cell in _raster(obj["ring"], low, high)}
    roads = {}
    for kind in ("road", "walk", "plaza"):
        for obj in data["roads"]:
            if obj.get("kind", "road") == kind and not obj.get("elevated"):
                for cell in _raster(obj["ring"], low, high):
                    if cell in footprints:
                        continue
                    if obj.get("confidence") == "lod3MultiSurface":
                        if obj["elevation"] + BASE_HEIGHT - heights[cell] > 4:
                            continue
                    roads[cell] = kind

    # Provide a continuous narrow verge wherever detailed sidewalks are absent.
    for cell in tuple(roads):
        if roads[cell] == "road":
            for neighbour in _adjacent(cell):
                if neighbour in heights and neighbour not in roads and neighbour not in footprints:
                    if abs(heights[neighbour] - heights[cell]) <= 1:
                        roads[neighbour] = "walk"

    layout = data.get("street_layout")
    if layout is None:
        layout = SAMPLE_LAYOUT if data.get("source", {}).get("version") == SAMPLE_VERSION else {}
    plaza = set(_raster(layout.get("plaza", []), low, high)) - footprints
    for cell in plaza:
        roads[cell] = "plaza"
    stripes = set()
    for obj in data.get("furniture", []):
        if obj["kind"] == "marking":
            for ring in obj.get("rings", []):
                cells = {cell for cell in _raster(ring, low, high) if roads.get(cell) == "road"}
                stripes.update(cells)
                if obj.get("code") == "1110":
                    roads.update(dict.fromkeys(cells, "crossing"))
    route = set()
    for start, finish, width in layout.get("crossings", ()):
        for cell, along in _crossing(start, finish, width, low, high):
            if cell in footprints:
                continue
            roads[cell] = "crossing"
            route.add(cell)
            if floor(along + 1) % 4 < 2:
                stripes.add(cell)

    flat = {}
    if route:
        level = round(median(heights[cell] for cell in route))
        landing = {n for cell in route for n in _adjacent(cell) if roads.get(n) in ("plaza", "walk")}
        flat = dict.fromkeys(route | landing, level)
    _grade(heights, roads, flat)
    for cell, y in heights.items():
        x, z = cell
        kind = roads.get(cell)
        material = MATERIAL.get(kind, "grass")
        if kind == "walk" and any(roads.get(n) == "road" for n in _adjacent(cell)):
            material = "gray"
        if cell in stripes:
            material = "white"
        world.surface[cell] = y
        world.paint(x, z, min(0, y - 3), y - 3, "stone")
        world.paint(x, z, y - 2, y - 1, "soil")
        world.paint(x, z, y, y, material)
    world.roads.update(roads)
    return {"terrain_gaps": gaps, "surface_min": min(heights.values()), "surface_max": max(heights.values())}
