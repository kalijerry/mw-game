"""按栋复用同款立面的竖列，并保留未触碰的室内体素。"""
from itertools import groupby
import re

from ..build.world import CODES, NAMES


def _pattern(normals, x, z, interval, mullion):
    if not normals:
        return 0
    if len(normals) > 1:
        return 1
    pos = z if normals[0][0] else x
    # 不同朝向的窗格周期与首层横梁。
    return 1 | (2 if pos % (interval + 2) >= 1 else 0) | (
        4 if pos % interval >= mullion else 0) | (8 if pos % (interval + 2) in (2, 3) else 0)


def _profile(floors, roof, style, ground, face, top_face, opening, stair):
    cladding, frame, accent, cap, _, _ = style
    base = min(ground + 1, floors[0])
    # 255 是不动原体素的标记，空气有自己的编号。
    line = bytearray(b'\xff') * (max(ground, roof + 1) - base + 1)

    def put(a, b, name):
        line[a-base:b-base+1] = CODES[name] * (b-a+1)

    datum = floors[0]
    put(base, datum, 'concrete')
    if ground > datum:
        put(datum + 1, ground, 'air')
    for level, (bottom, top) in enumerate(zip(floors, [*floors[1:], roof])):
        setback = level > 0 and bottom == floors[-1]
        if setback and top_face is None:
            put(bottom, bottom, frame)
            break
        if level != 1 or not stair:
            put(bottom, bottom, frame if face else 'concrete')
        wall = top_face if setback else face
        if not wall:
            continue
        if level == 0 and opening:
            if bottom + 4 < top:
                put(bottom + 4, top - 1, accent)
            continue
        put(bottom + 1, top - 1, cladding)
        if wall & (2 if not level else 4):
            put(bottom + 1, top - (2 if not level else 1), 'glass')
        if not level and wall & 8:
            put(top - 1, top - 1, accent)
    if top_face is not None:
        put(roof, roof, cap)
        if top_face and roof < 383:
            put(roof + 1, roof + 1, frame)
    return base, tuple((m.start(), m[0]) for m in re.finditer(b'[^\xff]+', line))


def paint(world, cells, faces, roof_cells, roof_faces, floors, roof, opening, stairs, style):
    profiles = {}
    interval, mullion = style[-2:]
    bulk = getattr(world, 'paint_profile', None)
    for x, z in cells:
        cell = x, z
        face = _pattern(faces[cell], x, z, interval, mullion)
        top = face if roof_faces is faces else (
            _pattern(roof_faces[cell], x, z, interval, mullion) if cell in roof_cells else None)
        key = world.ground(x, z), face, top, cell in opening, cell in stairs
        record = profiles.get(key)
        if record is None:
            record = profiles[key] = _profile(floors, roof, style, *key)
        base, runs = record
        if bulk:
            bulk(x, z, base, runs)
        else:
            for offset, row in runs:
                y = base + offset
                for material, group in groupby(row):
                    end = y + len(list(group))
                    world.paint(x, z, y, end-1, NAMES[material])
                    y = end
