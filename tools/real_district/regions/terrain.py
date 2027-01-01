"""按 1 米网格栅格化近似地面。河面、桥面和陆地各自有标高。"""
from math import hypot

import numpy as np

from .. import buildings, furniture
from ..build.world import Surface, World
from ..buildings import _cells
from .extent import LEGACY, bounds, field
from .landcover import BRIDGE, CODES, KIND, PARK, RIVER, Roads, cover, road_shapes
from .terrain_tiles import ASPHALT, BRIDGE_OFFSET, GRASS, PAVEMENT, WATER, TerrainTiles
from .vectors import areas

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
    for shape, kind, bridge in road_shapes(rows, river):
        cells = polygons(areas(shape), selection)
        if kind == 'rail':
            rail.update(cells)
            continue
        for p in cells:
            if kind == 'road':
                roads[p] = kind
            else:
                roads.setdefault(p, kind)
            if bridge:
                bridges.add(p)
    for p in rail:
        roads.setdefault(p, 'walk')
    for p in river:
        if p not in bridges:
            roads[p] = 'water'
    return roads, bridges & river


def ground_heights(elevation, width, depth, gain, expanded, *, output=None):
    if elevation.shape != (depth, width):
        raise ValueError('高程网格与场地范围不一致')
    center = elevation[depth // 2, width // 2]
    low, high = float('inf'), float('-inf')
    for start in range(0, depth, 64):
        relative = (elevation[start:start + 64] - center) * gain
        if not np.isfinite(relative).all():
            raise ValueError('高程网格含无效值')
        low, high = min(low, float(relative.min())), max(high, float(relative.max()))
    datum, factor = 64, 1
    if low + datum < 9.5 or high + datum > 190.5:
        if not expanded:
            raise ValueError('地势超出样板范围')
        factor = min(1.0, 180 / (high - low))
        datum = float(np.clip(datum, 10 - low * factor, 190 - high * factor))
    heights = np.empty((depth, width), dtype='B') if output is None else output
    for start in range(0, depth, 64):
        relative = (elevation[start:start + 64] - center) * gain
        if factor != 1:
            relative = relative * factor
        heights[start:start + 64] = np.rint(relative + datum)
    return heights


def legacy_cover(world, data, selection):
    river = set()
    for area in data['water']:
        cells = polygons([area], selection)
        if len(cells) >= 180:  # 喷泉与小水景留给局部精修
            river.update(cells)
    parks = polygons(data['green'], selection)
    world.roads, bridges = streets(data['roads'], river, selection)
    cover = Roads(world.bounds)
    for x, z in parks:
        cover.cells[z - cover.z, x - cover.x] |= PARK
    for x, z in river:
        cover.cells[z - cover.z, x - cover.x] |= RIVER
    for x, z in bridges:
        cover.cells[z - cover.z, x - cover.x] |= BRIDGE
    for (x, z), kind in world.roads.items():
        cover.cells[z - cover.z, x - cover.x] |= CODES[kind]
    return cover


def paint_materials(marks, heights, world_bounds, selection, expanded, locked_sample, *, output=None):
    xmin, zmin, xmax, zmax = world_bounds
    has_river = False
    lowest = 255
    for start in range(0, len(marks), 64):
        river = marks[start:start + 64] & RIVER != 0
        if river.any():
            has_river = True
            lowest = min(lowest, int(np.min(heights[start:start + 64], where=river, initial=255)))
    level = (lowest if has_river else 64) - 4
    left, front, right, back = selection
    materials = np.empty_like(heights) if output is None else output
    xs = np.arange(xmin, xmax)[None, :]
    for start in range(0, len(marks), 64):
        flags = marks[start:start + 64]
        y = heights[start:start + 64]
        z = np.arange(zmin + start, min(zmax, zmin + start + 64))[:, None]
        wet = flags & RIVER != 0
        bridge = wet & (flags & BRIDGE != 0)
        water = wet & ~bridge
        kinds = flags & KIND
        kinds[water] = CODES['water']
        if locked_sample:
            # 冻结样板保留既有草面分布，确保该版补丁仍可回放。
            inside = z >= np.where(wet, level - 3, y)
        else:
            inside = (xs >= left) & (xs < right) & (z >= front) & (z < back)
        grass = ~inside | ((kinds == 0) & (expanded | (flags & PARK != 0)))
        flags[:] = kinds
        mat = materials[start:start + 64]
        mat[:] = np.where(grass, GRASS, PAVEMENT)
        mat[kinds == CODES['road']] = ASPHALT
        mat[water] = WATER
        mat[bridge] += BRIDGE_OFFSET
        y[water] = level
    return materials, level


def ground(world, data, elevation, gain):
    selection = bounds(data.get('extent_m', LEGACY))
    xmin, zmin, xmax, zmax = world.bounds
    width, depth = xmax - xmin, zmax - zmin
    expanded = world.bounds != LEGACY_BOUNDS
    marks = cover(data, selection, world.bounds) if expanded else legacy_cover(world, data, selection)
    if expanded:
        world.roads = marks
    heights = ground_heights(elevation, width, depth, gain, expanded)
    materials, level = paint_materials(marks.cells, heights, world.bounds, selection, expanded,
                                       'extent_m' not in data)
    height_bytes = heights.tobytes()
    world.use_terrain(TerrainTiles(world.bounds, height_bytes, materials.tobytes(), level))
    if expanded:
        world.surface = Surface(world.bounds, height_bytes)
    else:
        world.surface = {(x, z): int(heights[z - zmin, x - xmin])
                         for z in range(zmin, zmax) for x in range(xmin, xmax)}


def lamps(world, doors, *, bounds=None):
    # 在车行路边选稀疏点，预留入口和行人通道。
    protected = furniture._protected(doors)
    count = 0
    candidates = (world.roads.walk_lamp_sites(bounds or world.bounds) if isinstance(world.roads, Roads) else
                  (p for p, kind in world.roads.items() if kind == 'walk'))
    for x, z in sorted(candidates):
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
    try:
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
    except BaseException:
        world.close()
        raise
