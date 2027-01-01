"""按 1 米网格栅格化近似地面。河面、桥面和陆地各自有标高。"""
from math import hypot

import numpy as np
from shapely.geometry import LineString

from .. import buildings, furniture
from ..build.world import World
from ..buildings import _cells
from .height_context_geometry import district_window
from .vectors import areas

WIDTHS = {'motorway': 6, 'trunk': 5, 'primary': 5, 'secondary': 4, 'tertiary': 3.5,
          'minor': 3, 'service': 2, 'living_street': 2}


def polygons(rows):
    cells = set()
    for region in rows:
        piece = _cells(region['ring'], -250, 250)
        for hole in region['holes']:
            piece.difference_update(_cells(hole, -250, 250))
        cells.update(piece)
    return cells


def streets(rows, river):
    roads, bridges, rail = {}, set(), set()
    for row in rows:
        kind, sub = row['kind'], row['subclass']
        line = LineString(row['line'])
        if kind == 'rail':
            rail.update(polygons(areas(line.buffer(6))))
            continue
        if sub == 'corridor' or (row['bridge'] and kind == 'walk' and not river):
            continue
        if kind == 'road':
            radius = WIDTHS.get(row['class'], 2.5)
            for p in polygons(areas(line.buffer(radius + 2))):
                roads.setdefault(p, 'walk')
                if row['bridge']:
                    bridges.add(p)
        else:
            radius = 3 if sub == 'pedestrian' else 1.2
        for p in polygons(areas(line.buffer(radius))):
            if kind == 'road':
                roads[p] = kind
            else:
                roads.setdefault(p, kind)
            if row['bridge']:
                bridges.add(p)
    for p in rail:
        roads.setdefault(p, 'walk')
    for p in river - bridges:
        roads[p] = 'water'
    return roads, bridges & river


def ground(world, data, elevation, gain):
    river = set()
    for area in data['water']:
        cells = polygons([area])
        if len(cells) >= 180:  # 喷泉与小水景留给局部精修
            river.update(cells)
    parks = polygons(data['green'])
    world.roads, bridges = streets(data['roads'], river)
    left, top, right, bottom = district_window(data).bounds
    if (right, bottom) != (250, 250):
        world.roads = {(x, z): kind for (x, z), kind in world.roads.items()
                       if left <= x < right and top <= z < bottom}
        bridges.intersection_update(world.roads)
    heights = np.rint((elevation - elevation[250, 250]) * gain).astype(int) + 64
    if heights.min() < 10 or heights.max() > 190:
        raise ValueError('地势超出样板范围')
    level = min((int(heights[z+250, x+250]) for x, z in river), default=64) - 4
    for j, row in enumerate(heights):
        for i, value in enumerate(row):
            x, z = cell = i - 250, j - 250
            y = int(value)
            kind = world.roads.get(cell)
            top = level - 3 if cell in river else y
            world.paint(x, z, 0, 0, 'bedrock')
            world.paint(x, z, 1, top-2, 'stone')
            world.paint(x, z, top-1, top, 'soil')
            if cell in river:
                world.paint(x, z, top+1, level, 'water')
                if cell not in bridges:
                    world.surface[cell] = level
                    continue
                world.paint(x, z, y-1, y-1, 'gray')
            world.surface[cell] = y
            inside = left <= x < right and top <= z < bottom
            material = 'grass' if not inside or (cell in parks and not kind) else 'pavement'
            world.paint(x, z, y, y, 'asphalt' if kind == 'road' else material)


def lamps(world, doors):
    # 在车行路边选稀疏点，预留入口和行人通道。
    protected = furniture._protected(doors)
    count = 0
    for (x, z), kind in sorted(world.roads.items()):
        if kind != 'walk' or (x, z) in protected or hypot(x, z) < 14:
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
    world = World()
    ground(world, data, elevation, gain)
    doors = buildings.generate(world, data)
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
