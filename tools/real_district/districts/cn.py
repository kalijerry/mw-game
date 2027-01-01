"""东门步行商业街。沿首版街巷布置原创双檐门廊和连续店面。"""
from math import hypot

NAME = '深圳东门老街'
CENTER = (22.54730, 114.11465)


def _reserve(doors):
    reserved = set()
    for d in doors:
        x, z, dx, dz = (d[k] for k in ('x', 'z', 'dx', 'dz'))
        for a in range(-1, 7):
            for b in range(-2, 3):
                reserved.add((x + dx*a - dz*b, z + dz*a + dx*b))
    return reserved


def _gate(world, reserved):
    # 开敞场地内的原创门廊。柱脚避开行车路面和入口，不主张复原实物。
    x, z = 3, 21
    feet = [(x, z+i) for i in (-7, -4, 4, 7)]
    if any(p in reserved or world.roads.get(p) in ('road', 'water') for p in feet):
        raise ValueError('门廊柱脚与通路冲突')
    base = max(world.ground(*p) for p in feet)
    for a in range(-2, 3):
        for t in range(-9, 10):
            ground = world.ground(x+a, z+t)
            if any(world.get(x+a, y, z+t) != 'air' for y in range(ground+1, base+13)):
                raise ValueError('门廊区域有既有构件')
    for px, pz in feet:
        y = world.ground(px, pz)
        top = base + (8 if abs(pz-z) == 4 else 6)
        world.paint(px, pz, y+1, y+1, 'stone')
        world.paint(px, pz, y+2, top-1, 'red')
        world.paint(px, pz, top, top, 'yellow')
    for t in range(-9, 10):
        inner = abs(t) <= 5
        y = base + (8 if inner else 6)
        if abs(t) <= 7:
            world.paint(x, z+t, base+6, base+6, 'wood')
        if abs(t) <= 4:
            world.paint(x, z+t, base+7, base+8, 'red' if abs(t) > 2 else 'gray')
            if t in (-3, 3):
                world.paint(x, z+t, base+5, base+5, 'light')
        for a in range(-2, 3):
            ridge = y + 3 - abs(a) + int(abs(t) in (5, 9))
            world.paint(x+a, z+t, ridge, ridge, 'gray' if a else 'black')
            if abs(a) == 1 and abs(t) in (0, 4, 7):
                world.paint(x+a, z+t, ridge-1, ridge-1, 'yellow')
    return [x, base, z]


def _shops(world, doors, reserved):
    bays = 0
    for d in doors:
        x, z, dx, dz, y = (d[k] for k in ('x', 'z', 'dx', 'dz', 'y'))
        if hypot(x, z) > 98:
            continue
        # 仅在现有连续墙段外伸檐板。保留楼体原窗、门洞与路面。
        for i in range(-14, 15):
            fx, fz = x-dz*i, z+dx*i
            if world.get(fx, y+3, fz) == 'air':
                continue
            edge = [(fx+dx*j, fz+dz*j) for j in (1, 2)]
            if any(p in reserved or p not in world.surface or
                   world.roads.get(p) in ('road', 'water') or y+3-world.ground(*p) < 4
                   for p in edge):
                continue
            if any(world.get(px, h, pz) != 'air' for px, pz in edge for h in range(y+2, y+5)):
                continue
            for px, pz in edge:
                world.paint(px, pz, y+3, y+3, 'red' if i % 6 else 'wood')
            px, pz = edge[-1]
            if i % 6 == 0:
                world.paint(px, pz, y+2, y+2, 'light')
            elif i % 6 == 3:
                world.paint(px, pz, y+4, y+4, 'yellow')
            bays += 1
    return bays


def polish(world, doors, data):
    if not any(r['subclass'] == 'pedestrian' for r in data['roads']):
        raise ValueError('缺少步行商业街线位')
    reserved = _reserve(doors)
    gate = _gate(world, reserved)
    bays = _shops(world, doors, reserved)
    for x in range(-11, 32):
        for z in (16, 17, 25, 26):
            if world.roads.get((x, z)) in ('water', 'road') or (x, z) in reserved:
                continue
            y = world.ground(x, z)
            if world.get(x, y, z) == 'pavement':
                world.paint(x, z, y, y, 'brick' if z in (17, 25) else 'stone')
    return {'street': (21.5, 65.5, 20.5, 268, 12), 'above': (56, 128, 85, 327, -38),
            'night': (-12.5, 65.4, 21.5, 88, 11),
            'report': {'gate': gate, 'awning_sections': bays}}
