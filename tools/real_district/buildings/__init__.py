"""街区建筑栅格化和临街入口。"""
from collections import deque
from math import ceil, isfinite
from statistics import median
from zlib import crc32

from .facades import candidates, decorate

DIRECTIONS = ((1, 0), (0, 1), (-1, 0), (0, -1))
PUBLIC = {"walk", "plaza", "crossing"}
STYLES = (
    ("concrete", "gray", "blue", "concrete", 5, 2),
    ("brick", "white", "red", "stone", 4, 1),
    ("white", "gray", "blue", "gray", 6, 2),
    ("gray", "metal", "yellow", "metal", 5, 1),
    ("concrete", "white", "gray", "pavement", 3, 1),
)


def _cells(ring, bounds):
    if len(ring) < 3:
        return set()
    xmin, zmin, xmax, zmax = bounds
    edges = list(zip(ring, [*ring[1:], ring[0]]))
    cells = set()
    z_values = [point[1] for point in ring]
    for z in range(max(zmin, ceil(min(z_values) - 0.5)),
                   min(zmax, ceil(max(z_values) - 0.5))):
        row = z + 0.5
        crossings = sorted(
            ax + (bx - ax) * (row - az) / (bz - az)
            for (ax, az), (bx, bz) in edges
            if min(az, bz) <= row < max(az, bz)
        )
        for left, right in zip(crossings[::2], crossings[1::2]):
            cells.update((x, z) for x in range(max(xmin, ceil(left - 0.5)),
                                               min(xmax, ceil(right - 0.5))))
    return cells


def _faces(cells):
    return {(x, z): tuple((dx, dz) for dx, dz in DIRECTIONS
                          if (x + dx, z + dz) not in cells)
            for x, z in cells}


def height_plan(building):
    """返回相对建筑基底的米数、层数和估高依据。"""
    height = building.get("height")
    floors = building.get("floors")
    floors = floors if isinstance(floors, int) and 0 < floors < 9999 else None
    if isinstance(height, (int, float)) and isfinite(height) and height > 0:
        span = max(3, round(height))
        return span, min(floors or max(1, round(span / 4)), span // 3), "measured"
    if floors:
        return 4 * floors + 1, floors, "floor_count"
    xs, zs = zip(*building["ring"])
    width = min(max(xs) - min(xs), max(zs) - min(zs))
    floors = 1 if width < 6 else 2 if width < 12 else 3
    return 4 * floors + 1, floors, "footprint_width"


def _stairs(interior):
    for x, z in sorted(interior):
        for dx, dz in DIRECTIONS[:2]:
            area = tuple((x + i * dx - j * dz, z + i * dz + j * dx)
                         for i in range(8) for j in range(2))
            # 保留两端至少一排可站立格。
            landings = {(x + i * dx - j * dz, z + i * dz + j * dx)
                        for i in (-1, 8) for j in range(2)}
            if landings.issubset(interior) and all(cell in interior for cell in area):
                return area
    return ()


def _approach(world, bounds, claimed, x, z, dx, dz):
    """沿入口法线寻找相邻步道，并核对三格宽的进门地面。"""
    center = (x + dx, z + dz)
    xmin, zmin, xmax, zmax = bounds
    if not (xmin <= center[0] < xmax and zmin <= center[1] < zmax):
        return None
    datum = world.ground(*center)
    previous = datum
    for distance in range(1, 7):
        cells = [(x + distance * dx - shift * dz, z + distance * dz + shift * dx)
                 for shift in (-1, 0, 1)]
        if any((a, b) in claimed or not (xmin <= a < xmax and zmin <= b < zmax)
               or world.roads.get((a, b)) == "road" for a, b in cells):
            return None
        grades = [world.ground(*cell) for cell in cells]
        if (max(grades) - min(grades) > 1
                or abs(grades[1] - previous) > 1):
            return None
        if world.roads.get(cells[1]) in PUBLIC:
            return distance, datum
        previous = grades[1]
    return None


def _entry(world, bounds, claimed, faces, interior):
    choices = []
    for (x, z), normals in faces.items():
        for dx, dz in normals:
            opening = tuple((x - side * dz, z + side * dx) for side in (-1, 0, 1))
            if not all((dx, dz) in faces.get(cell, ()) and
                       (cell[0] - dx, cell[1] - dz) in interior for cell in opening):
                continue
            prospect = _approach(world, bounds, claimed, x, z, dx, dz)
            if prospect:
                distance, datum = prospect
                choices.append((x * x + z * z, distance, x, z, dx, dz, datum, opening))
    return min(choices) if choices else None


def _component(interior, start):
    shadows = {start: None}
    queue = deque([start])
    while queue:
        x, z = queue.popleft()
        for dx, dz in DIRECTIONS:
            neighbor = x + dx, z + dz
            if neighbor in interior and neighbor not in shadows:
                shadows[neighbor] = (x, z)
                queue.append(neighbor)
    return shadows


def _paint(world, cells, faces, roof_cells, floor_y, roof, opening, stairs, style):
    cladding, frame, accent, roof_surface, interval, mullion = style
    datum = floor_y[0]
    roof_faces = faces if roof_cells == cells else _faces(roof_cells)
    top_floor = floor_y[-1]
    for x, z in sorted(cells):
        cell = x, z
        ground = world.ground(x, z)
        world.paint(x, z, min(ground + 1, datum), datum, "concrete")
        if ground > datum:
            world.paint(x, z, datum + 1, ground, "air")
        normals = faces[cell]
        for level, (bottom, top) in enumerate(zip(floor_y, [*floor_y[1:], roof])):
            setback = level > 0 and bottom == top_floor
            if setback and cell not in roof_cells:
                world.paint(x, z, bottom, bottom, frame)
                break
            if level != 1 or cell not in stairs:
                world.paint(x, z, bottom, bottom, frame if normals else "concrete")
            story_normals = roof_faces[cell] if setback else normals
            if not story_normals:
                continue
            if level == 0 and cell in opening:
                if bottom + 4 < top:
                    world.paint(x, z, bottom + 4, top - 1, accent)
                continue
            world.paint(x, z, bottom + 1, top - 1, cladding)
            if len(story_normals) == 1:
                dx, _ = story_normals[0]
                position = z if dx else x
                pane = position % (interval + 2) >= 1 if level == 0 else position % interval >= mullion
                first, last = (bottom + 1, top - 2) if level == 0 else (bottom + 1, top - 1)
                if pane and first <= last:
                    world.paint(x, z, first, last, "glass")
                if level == 0 and position % (interval + 2) in (2, 3):
                    world.paint(x, z, top - 1, top - 1, accent)
        if cell in roof_cells:
            world.paint(x, z, roof, roof, roof_surface)
            if roof_faces[cell] and roof < 383:
                world.paint(x, z, roof + 1, roof + 1, frame)


def generate(world, data, *, bounds=None):
    """创建建筑外壳，返回按距中心排序的入口及净空。"""
    if bounds is None:
        bounds = world.bounds
    plots = []
    claimed = set()
    for building in sorted(data["buildings"], key=lambda building: building["id"]):
        cells = _cells(building["ring"], bounds)
        for hole in building.get("holes", ()):
            cells.difference_update(_cells(hole, bounds))
        cells = {cell for cell in cells if cell not in claimed and cell not in world.roads}
        if cells:
            plots.append((building, cells))
            claimed.update(cells)

    featured = candidates(plots)
    entrances = []
    for building, cells in plots:
        faces = _faces(cells)
        interior = {cell for cell, normals in faces.items() if not normals}
        span, count, source = height_plan(building)
        entry = _entry(world, bounds, claimed, faces, interior) if span >= 4 else None
        boundary = [cell for cell, normals in faces.items() if normals]
        datum = entry[6] if entry else round(median(world.ground(*cell) for cell in boundary))
        roof = min(datum + span, 383)
        span = roof - datum
        if span < 3:
            continue
        count = min(count, span // 3)
        if entry and span < 4:
            entry = None
        if entry and span // count < 4:
            count = min(count, span // 4)
        floor_y = [datum + (span * level + count - 1) // count for level in range(count)]
        roof_cells = cells
        if count > 1 and building.get("roof_ring"):
            roof_cells = (_cells(building["roof_ring"], bounds) & cells) or cells
        opening = ()
        stairs = ()
        if entry:
            _, _, x, z, dx, dz, _, opening = entry
            component = _component(interior, (x - dx, z - dz))
            reachable = set(component)
            if count > 1 and floor_y[1] - datum < 9:
                upper = interior if count > 2 else {cell for cell, normals in
                                                    _faces(roof_cells).items() if not normals}
                stairs = _stairs(reachable & upper)
            path = set(opening)
            if stairs:
                position = min(stairs, key=lambda cell: abs(cell[0] - x) + abs(cell[1] - z))
                while position is not None:
                    path.add(position)
                    position = component[position]
            xs, zs = zip(*cells)
            entrances.append(dict(id=building["id"], x=x, y=datum + 1, z=z, dx=dx, dz=dz,
                                  interior=sorted(reachable), floor_y=floor_y,
                                  bounds=[min(xs), min(zs), max(xs), max(zs)],
                                  object_bounds=[min(xs), datum, min(zs),
                                                 max(xs), min(383, roof + 1), max(zs)],
                                  stairs=list(stairs), path=sorted(path), height_source=source))
        style = STYLES[crc32(building["id"].encode("utf-8")) % len(STYLES)]
        _paint(world, cells, faces, roof_cells, floor_y, roof, opening, stairs, style)
        if building["id"] in featured:
            decorate(world, claimed, faces, roof_cells, floor_y, roof, opening, building["id"])
    return sorted(entrances, key=lambda entry: (entry["x"] ** 2 + entry["z"] ** 2, entry["id"]))
