"""哈克市场的砖拱高架、车站屋面和广场摊位。"""
from collections import defaultdict
from math import atan2, ceil, degrees, floor, hypot, sqrt

NAME = "柏林哈克市场"
CENTER = (52.52310, 13.40265)
MARKET = (9, -7)
STATION = (-51, 46)
WALK = {"walk", "plaza"}
TRAVEL = {"plaza", "road", "crossing", "water"}
LOWER_LEVEL = {"tram", "subway", "disused", "abandoned"}


def _open(world, cell, low, high):
    x, z = cell
    return all(world.get(x, y, z) == "air" for y in range(low, high + 1))


def _doorways(doors):
    protected = {tuple(cell) for door in doors for cell in door.get("path", ())}
    for door in doors:
        x, z, dx, dz = (door[key] for key in ("x", "z", "dx", "dz"))
        protected.update((x + along * dx - side * dz, z + along * dz + side * dx)
                         for along in range(8) for side in (-1, 0, 1))
    return protected


def _nearest(x, z, segment):
    (ax, az), (bx, bz) = segment
    dx, dz = bx - ax, bz - az
    step = max(0, min(1, ((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz)))
    return ax + step * dx, az + step * dz


def _distance(x, z, segment):
    px, pz = _nearest(x, z, segment)
    return (px - x) ** 2 + (pz - z) ** 2


def _segments(roads):
    segments = set()
    elevated = set()
    for road in roads:
        kinds = {str(road.get(key, "")).casefold().replace("-", "_")
                 for key in ("class", "subclass")}
        bridge = road.get("bridge")
        if (road.get("kind") != "rail" or kinds & LOWER_LEVEL
                or ("light_rail" in kinds and not bridge)):
            continue
        line = road.get("line", ())
        for first, second in zip(line, line[1:]):
            if first == second:
                continue
            segment = tuple(sorted((tuple(first), tuple(second))))
            if bridge or _distance(*STATION, segment) <= 165 ** 2:
                segments.add(segment)
                if bridge:
                    elevated.add(segment)
    if elevated:
        keep = set(elevated)
        rail_anchors = {point for segment in elevated for point in segment}
        for segment in segments - elevated:
            if (any(_distance(*point, segment) < 10 ** 2 for point in rail_anchors)
                    or _distance(*STATION, segment) <= 48 ** 2):
                keep.add(segment)
        segments = keep
    return sorted(segments)


def _line_cells(world, segments, width):
    cells = {}
    for segment in segments:
        (ax, az), (bx, bz) = segment
        for x in range(max(world.low, floor(min(ax, bx) - width)),
                       min(world.high, ceil(max(ax, bx) + width))):
            for z in range(max(world.low, floor(min(az, bz) - width)),
                           min(world.high, ceil(max(az, bz) + width))):
                cell = x, z
                distance = _distance(x + 0.5, z + 0.5, segment)
                if distance <= width ** 2 and distance < cells.get(cell, float("inf")):
                    cells[cell] = distance
    return cells


def _bed(world, segments):
    cells = _line_cells(world, segments, 3.5)
    rows = defaultdict(list)
    for x, z in cells:
        rows[x].append(z)
    # 本地高架的平行轨共用桥面，填补轨道数据间的站台及桥台窄缝。
    for x, row in rows.items():
        row.sort()
        for north, south in zip(row, row[1:]):
            if 1 < south - north <= 10:
                for z in range(north + 1, south):
                    cells[x, z] = 3.5 ** 2
    return cells


def _deck(world, protected, bed, anchor, axis):
    if not bed:
        return None, {}, 0
    deck = max(world.ground(*cell) for cell in bed) + 7
    if deck > 372:
        return None, {}, 0
    tx, tz = axis
    ax, az = anchor
    columns, plan, edges = {}, [], defaultdict(list)
    for x, z in bed:
        edges[x].append(z)
    sides = {x: (min(row), max(row)) for x, row in edges.items()}
    supports = 0
    for (x, z), distance in sorted(bed.items()):
        cell = x, z
        if not _open(world, cell, deck - 1, deck + 1):
            continue
        along = (x + 0.5 - ax) * tx + (z + 0.5 - az) * tz
        across = (z + 0.5 - az) * tx - (x + 0.5 - ax) * tz
        phase = abs((along + 5.5) % 11 - 5.5)
        grade = world.ground(x, z)
        road = world.roads.get(cell)
        edge = min(z - sides[x][0], sides[x][1] - z) <= 2
        if cell in protected or road in TRAVEL or (road == "walk" and not edge):
            wall_bottom = deck - 1
        elif phase < 1.2:
            wall_bottom = grade + 1
        else:
            rise = round(4 * sqrt(max(0, 1 - ((phase - 5.5) / 5.5) ** 2)))
            wall_bottom = max(grade + 2, deck - 6 + rise)
        if not _open(world, cell, wall_bottom, deck - 1):
            wall_bottom = deck - 1
        if wall_bottom == grade + 1:
            supports += 1
        plan.append((x, z, wall_bottom, distance))
        columns[cell] = (along, across)
    if not supports:
        return None, {}, 0
    for x, z, wall_bottom, distance in plan:
        world.paint(x, z, wall_bottom, deck - 1, "brick")
        world.paint(x, z, deck, deck, "gray")
        if 0.12 <= distance <= 1.05:
            world.paint(x, z, deck + 1, deck + 1, "metal")
    return deck, columns, supports


def _station_roof(world, deck, columns):
    if deck is None:
        return 0
    spans = defaultdict(list)
    for cell, (along, across) in columns.items():
        if abs(along) <= 54:
            spans[round(along)].append((across, cell))
    roof_cells = 0
    for band, section in sorted(spans.items()):
        edge_min = min(a for a, _ in section)
        edge_max = max(a for a, _ in section)
        mid = (edge_min + edge_max) * 0.5
        half_width = max(1.0, (edge_max - edge_min) / 2)
        if half_width < 3.5:
            continue
        for across, (x, z) in section:
            cross = abs(across - mid) / half_width
            top = deck + 4 + round(3 * (1 - cross ** 2))
            if not _open(world, (x, z), deck + 2, top):
                continue
            if cross > 0.92:
                world.paint(x, z, deck + 2, top - 1, "brick" if band % 5 in (0, 1) else "glass")
            roof = "glass" if band % 8 in (2, 3) or cross < 0.24 else "metal"
            world.paint(x, z, top, top, roof)
            if abs(band) == 53 and cross < 0.65:
                world.paint(x, z, top - 1, top - 1, "glass")
            roof_cells += 1
    return roof_cells


def _arch_lights(world, deck, columns):
    if deck is None:
        return []
    bands = defaultdict(list)
    for cell, (along, across) in columns.items():
        if abs(along) <= 53 and abs((along + 5.5) % 11 - 5.5) > 4.6:
            bands[floor(along / 11)].append((across, cell))
    points = []
    for band, row in sorted(bands.items()):
        if band % 2:
            continue
        _, (x, z) = min(row)
        world.paint(x, z, deck - 1, deck - 1, "light")
        points.append((x, deck - 1, z))
    return points


def _market(world, protected, corridors, deck_cells):
    shades = ("red", "blue", "yellow", "red", "blue")
    mx, mz = MARKET
    candidates = [(x, z) for x in range(mx - 22, mx + 23) for z in range(mz - 16, mz + 17)
                  if world.roads.get((x, z)) in WALK | {None}]
    candidates.sort(key=lambda c: ((c[0] - mx) ** 2 + (c[1] - mz) ** 2, c))
    stalls, paved, blocked = [], set(), deck_cells | corridors
    for x, z in candidates:
        if len(stalls) >= len(shades):
            break
        if any(abs(x - px) < 9 and abs(z - pz) < 7 for px, pz in stalls):
            continue
        margin = {(x + dx, z + dz) for dx in range(-4, 5) for dz in range(-3, 4)}
        if margin & protected or any(world.roads.get(cell) not in WALK | {None} for cell in margin):
            continue
        plot = {(x + dx, z + dz) for dx in range(-2, 3) for dz in range(-1, 2)}
        if plot & blocked:
            continue
        grade = world.ground(x, z)
        source_walk = {cell for cell in margin if world.roads.get(cell) in WALK and cell not in paved}
        if not source_walk:
            continue
        if any(world.roads.get(cell) is None for cell in margin):
            if plot & source_walk:
                continue
            if any(abs(world.ground(*cell) - grade) > 1 or
                   not _open(world, cell, world.ground(*cell) + 1, world.ground(*cell) + 2)
                   for cell in margin):
                continue
        if any(abs(world.ground(*cell) - grade) > 1 or
               not _open(world, cell, world.ground(*cell) + 1, grade + 4) for cell in plot):
            continue
        for px, pz in sorted(margin - source_walk - paved):
            foot = world.ground(px, pz)
            world.paint(px, pz, foot, foot, "pavement")
            world.roads[px, pz] = "plaza"
            paved.add((px, pz))
        color = shades[len(stalls)]
        for px, pz in sorted(plot):
            edge = abs(px - x)
            if edge == 2 and abs(pz - z) == 1:
                world.paint(px, pz, world.ground(px, pz) + 1, grade + 3, "wood")
            if pz == z + 1 and edge < 2:
                world.paint(px, pz, grade + 1, grade + 1, "wood")
            y = grade + 4 if pz == z else grade + 3
            world.paint(px, pz, y, y, "white" if edge == 1 else color)
        world.paint(x, z, grade + 3, grade + 3, "light")
        stalls.append((x, z))
    return stalls, len(paved)


def _cameras(world, placed, anchor, deck):
    mx, mz = MARKET
    tx, tz = anchor
    # 视线取广场与站体之间，两个步行机位从不同侧边构图。
    target = ((tx + mx) / 2, (tz + mz) / 2)
    above_y = max(world.ground(mx, mz), deck or 0) + 52
    vx, vz = mx + 62, mz - 27
    above_yaw = degrees(atan2(target[0] - vx, vz - target[1])) % 360
    above_pitch = degrees(atan2(world.ground(mx, mz) + 5 - above_y,
                                hypot(target[0] - vx, target[1] - vz)))
    result = {"above": (vx, above_y, vz, round(above_yaw, 2), round(above_pitch, 2))}
    for name, (cx, cz) in (("street", (mx + 15, mz - 12)), ("night", (mx - 18, mz - 14))):
        candidates = [(x, z) for x in range(cx - 17, cx + 18) for z in range(cz - 17, cz + 18)
                      if world.roads.get((x, z)) in WALK | {"road", "crossing"}
                      and _open(world, (x, z), world.ground(x, z) + 1, world.ground(x, z) + 3)]
        if not candidates:
            continue
        x, z = min(candidates, key=lambda c: (world.roads.get(c) not in WALK,
                                             (c[0] - cx) ** 2 + (c[1] - cz) ** 2, c))
        y = world.ground(x, z) + 2
        focus = ((placed[0][0] * 2 + tx) / 3, (placed[0][1] * 2 + tz) / 3) if placed else target
        direction = round(degrees(atan2(focus[0] - x, z - focus[1])) % 360, 2)
        result[name] = (x, y, z, direction, 4 if name == "street" else 1)
    return result


def polish(world, doors, data):
    """从高架铁路数据布置桥轨并在真实步行面加入原创摊位。"""
    protected = _doorways(doors)
    roads = data.get("roads", ())
    footways = [(first, last) for road in roads if road.get("kind") == "walk"
                and road.get("subclass") != "platform" and not road.get("bridge")
                for first, last in zip(road["line"], road["line"][1:]) if first != last]
    corridors = _line_cells(world, footways, 2.3).keys()
    segments = _segments(roads)
    anchor = STATION
    deck, columns, supports = None, {}, 0
    if segments:
        nearest = min(segments, key=lambda line: _distance(*STATION, line))
        anchor = _nearest(*STATION, nearest)
        (ax, az), (bx, bz) = nearest
        length = hypot(bx - ax, bz - az)
        axis = (bx - ax) / length, (bz - az) / length
        deck, columns, supports = _deck(world, protected | corridors, _bed(world, segments), anchor, axis)
    roof_cells = _station_roof(world, deck, columns)
    lights = _arch_lights(world, deck, columns)
    stalls, paved = _market(world, protected, corridors, columns.keys())
    cameras = _cameras(world, stalls, anchor, deck)
    cameras["report"] = {"rail_segments": len(segments), "deck_y": deck,
                         "deck_cells": len(columns), "support_cells": supports,
                         "station_roof_cells": roof_cells, "arch_lights": lights, "market_stalls": stalls,
                         "market_paving": paved,
                         "structures": "走向取冻结铁路线，桥高与拱距为体素设计，摊位为原创布局"}
    return cameras
