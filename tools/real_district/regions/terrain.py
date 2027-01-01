"""按 1 米网格栅格化近似地面。河面、桥面和陆地各自有标高。"""
from functools import lru_cache
from math import hypot

import numpy as np
from shapely.geometry import LineString

from .. import buildings, furniture
from ..build.world import CODES, HEIGHT, Surface, World
from ..buildings import _cells
from .extent import LEGACY, bounds, field
from .vectors import areas

WIDTHS = {'motorway': 6, 'trunk': 5, 'primary': 5, 'secondary': 4, 'tertiary': 3.5,
          'minor': 3, 'service': 2, 'living_street': 2}
LEGACY_BOUNDS = bounds(LEGACY)


def polygons(rows, selection=LEGACY_BOUNDS):
    cells = set()
    for region in rows:
        piece = _cells(region['ring'], selection)
        for hole in region['holes']:
            piece.difference_update(_cells(hole, selection))
        cells.update(piece)
    return cells


def streets(rows, river, selection=LEGACY_BOUNDS):
    roads, bridges, rail = {}, set(), set()
    for row in rows:
        kind, sub = row['kind'], row['subclass']
        line = LineString(row['line'])
        if kind == 'rail':
            rail.update(polygons(areas(line.buffer(6)), selection))
            continue
        if sub == 'corridor' or (row['bridge'] and kind == 'walk' and not river):
            continue
        if kind == 'road':
            radius = WIDTHS.get(row['class'], 2.5)
            for p in polygons(areas(line.buffer(radius + 2)), selection):
                roads.setdefault(p, 'walk')
                if row['bridge']:
                    bridges.add(p)
        else:
            radius = 3 if sub == 'pedestrian' else 1.2
        for p in polygons(areas(line.buffer(radius)), selection):
            if kind == 'road':
                roads[p] = kind
            else:
                roads.setdefault(p, kind)
            if row['bridge']:
                bridges.add(p)
    for p in rail:
        roads.setdefault(p, 'walk')
    for p in river:
        if p not in bridges:
            roads[p] = 'water'
    return roads, bridges & river


def ground_heights(elevation, width, depth, gain, expanded):
    if elevation.shape != (depth, width) or not np.isfinite(elevation).all():
        raise ValueError('高程网格与场地范围不一致或含无效值')
    relative = (elevation - elevation[depth // 2, width // 2]) * gain
    low, high = float(relative.min()), float(relative.max())
    datum = 64
    if low + datum < 9.5 or high + datum > 190.5:
        if not expanded:
            raise ValueError('地势超出样板范围')
        factor = min(1.0, 180 / (high - low))
        relative *= factor
        datum = float(np.clip(datum, 10 - low * factor, 190 - high * factor))
    return np.rint(relative + datum).astype('uint8')


@lru_cache(maxsize=1024)
def column(ground_y, material, water_y=None):
    soil_y = ground_y if water_y is None else water_y - 3
    base = CODES['bedrock'] + CODES['stone'] * (soil_y - 2) + CODES['soil'] * 2
    if water_y is None:
        base = base[:-1] + CODES[material]
    else:
        base += CODES['water'] * 3
        if material != 'water':
            base += b'\0' * (ground_y - water_y - 2) + CODES['gray'] + CODES[material]
    return base.ljust(HEIGHT, b'\0')


@lru_cache(maxsize=32)
def uniform_tile(column_data):
    return column_data * 256


def ground_material(kind, *, inside, park, expanded):
    if kind == 'water':
        return 'water'
    if kind == 'road':
        return 'asphalt'
    grass = not inside or (not kind and (expanded or park))
    return 'grass' if grass else 'pavement'


def ground(world, data, elevation, gain):
    selection = bounds(data.get('extent_m', LEGACY))
    river = set()
    for area in data['water']:
        cells = polygons([area], selection)
        if len(cells) >= 180:  # 喷泉与小水景留给局部精修
            river.update(cells)
        del cells
    parks = polygons(data['green'], selection)
    world.roads, bridges = streets(data['roads'], river, selection)
    xmin, zmin, xmax, zmax = world.bounds
    width, depth = xmax - xmin, zmax - zmin
    left, front, right, back = selection
    expanded = world.bounds != LEGACY_BOUNDS
    locked_sample = 'extent_m' not in data
    heights = ground_heights(elevation, width, depth, gain, expanded)
    level = min((int(heights[z - zmin, x - xmin]) for x, z in river), default=64) - 4
    del river
    for tz in range(zmin // 16, (zmax - 1) // 16 + 1):
        for tx in range(xmin // 16, (xmax - 1) // 16 + 1):
            columns = []
            x0, z0 = tx * 16, tz * 16
            for z in range(max(zmin, z0), min(zmax, z0 + 16)):
                row = heights[z - zmin]
                for x in range(max(xmin, x0), min(xmax, x0 + 16)):
                    cell = x, z
                    y = int(row[x - xmin])
                    kind = world.roads.get(cell)
                    wet = kind == 'water' or cell in bridges
                    inside = left <= x < right and front <= z < back
                    if locked_sample:
                        # 旧快照保留既有草面分布，确保已锁定的底图补丁仍可回放。
                        inside = z >= (level - 3 if wet else y)
                    material = ground_material(kind, inside=inside, park=cell in parks,
                                               expanded=expanded)
                    if kind == 'water':
                        row[x - xmin] = level
                    columns.append(column(y, material, level if wet else None))
            if len(columns) == 256 and all(col is columns[0] for col in columns):
                tile = uniform_tile(columns[0])
            elif len(columns) == 256:
                tile = bytearray(b''.join(columns))
            else:
                tile = bytearray(256 * HEIGHT)
                rows = (min(xmax, x0 + 16) - max(xmin, x0))
                start = ((max(zmin, z0) - z0) * 16 + max(xmin, x0) - x0) * HEIGHT
                for i in range(0, len(columns), rows):
                    tile[start:start + rows * HEIGHT] = b''.join(columns[i:i + rows])
                    start += 16 * HEIGHT
            world.tiles[tx, tz] = tile
    if world.bounds == LEGACY_BOUNDS:
        world.surface = {(x, z): int(heights[z - zmin, x - xmin])
                         for z in range(zmin, zmax) for x in range(xmin, xmax)}
    else:
        world.surface = Surface(world.bounds, heights.tobytes())


def lamps(world, doors):
    # 在车行路边选稀疏点，预留入口和行人通道。
    protected = furniture._protected(doors)
    count = 0
    for x, z in sorted(p for p, kind in world.roads.items() if kind == 'walk'):
        if (x, z) in protected or hypot(x, z) < 14:
            continue
        if (x * 149 + z * 613) % 59:
            continue
        adjacent = ((x+1, z), (x-1, z), (x, z+1), (x, z-1))
        if not any(world.roads.get(p) == 'road' for p in adjacent):
            continue
        if any(world.roads.get(p) not in ('road', 'walk') for p in adjacent):
            continue
        y = world.ground(x, z)
        if any(world.get(x, y+h, z) != 'air' for h in range(1, 6)):
            continue
        world.paint(x, z, y+1, y+3, 'gray')
        world.paint(x, z, y+4, y+4, 'light')
        world.paint(x, z, y+5, y+5, 'black')
        count += 1
    return count


def make(data, elevation, gain):
    extent = data.get('extent_m', LEGACY)
    world = World(bounds=bounds(field(extent)))
    ground(world, data, elevation, gain)
    doors = buildings.generate(world, data, bounds=bounds(extent))
    if not doors:
        raise ValueError('无可用入口')
    sources = {plot['id']: plot['height_source'] for plot in data['buildings']
               if 'height_source' in plot}
    for door in doors:
        if door['id'] in sources:
            door['height_source'] = sources[door['id']]
        elif door['height_source'] == 'measured':
            door['height_source'] = 'render_estimate'
    return world, doors, lamps(world, doors)
