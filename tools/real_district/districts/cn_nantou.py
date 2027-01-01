"""以预留的南门轮廓和南北步行线定位城门，街边陈设为原创设计。"""
from math import atan2, degrees, hypot

NAME = '深圳南头古城'
CENTER = (22.54626, 113.91601)
STREET = (-30, 176)


def _axis(data):
    plots = [p for p in data['buildings'] if p['id'] in data['reserved']]
    if len(plots) != 1:
        raise ValueError('须保留南门轮廓')
    ring = plots[0]['ring'][:-1]
    x, z = (round(sum(v) / len(v)) for v in zip(*ring))
    if hypot(x+34, z-157) > 5:
        raise ValueError('南门位置不符')
    lines = [r['line'] for r in data['roads'] if r['subclass'] == 'pedestrian' and not r['bridge']]
    near = [(a, b) for line in lines for a, b in line if hypot(a-x, b-z) < 9]
    if not any(b < z for _, b in near) or not any(b > z for _, b in near):
        raise ValueError('步行街未在门洞两端相接')
    return x, z


def _portal(w, x, z):
    # 门洞沿南北向，轮廓两侧约一格高差留给台基。五格拱顶上再做矮垛。
    y = max(w.ground(x+a, z+b) for a in range(-7,8) for b in range(-3,4))
    count = 0
    for a in range(-7, 8):
        for b in range(-3, 4):
            u, v = x+a, z+b
            floor = w.ground(u, v)
            if w.roads.get((u, v)) in ('road', 'water') or any(
                    w.get(u, h, v) != 'air' for h in range(floor+1, y+9)):
                raise ValueError('南门与现有车道或楼体相交')
            if abs(a) <= 2:
                w.paint(u, v, floor, floor, 'pavement')
                opening = 4 if abs(a) < 2 else 3
                w.paint(u, v, y+opening+1, y+5, 'stone')
                if not b and abs(a) == 2:
                    w.paint(u, v, y+4, y+4, 'light')
            else:
                w.paint(u, v, floor+1, y+1, 'stone')
                w.paint(u, v, y+2, y+4, 'brick' if (a+b) % 3 else 'gray')
                w.paint(u, v, y+5, y+5, 'stone')
                if abs(a) == 3 and abs(b) == 3:
                    w.paint(u, v, y+1, y+4, 'concrete')
            if abs(b) == 3:
                w.paint(u, v, y+6, y+6, 'gray')
                if a % 3 and abs(a) > 1:
                    w.paint(u, v, y+7, y+7, 'stone')
                if abs(a) <= 1:
                    w.paint(u, v, y+6, y+6, 'wood')
            count += 1
    return count


def _bay(w, center, z, side, theme):
    u = center + side*6
    footprint = [(u+dx, z+dz) for dx in range(-2, 3) for dz in range(-3, 4)]
    if any(p in w.roads or p not in w.surface for p in footprint):
        return False
    y = max(w.ground(*p) for p in footprint)
    for a, b in footprint:
        if y-w.ground(a, b) > 1 or any(w.get(a, h, b) != 'air' for h in range(w.ground(a,b)+1, y+7)):
            return False
    for a, b in footprint:
        h = y+4+int(abs(a-u) < 2)
        w.paint(a, b, h, h, 'gray' if abs(b-z) == 3 else theme)
        if abs(a-u) == 1 and abs(b-z) == 2:
            w.paint(a, b, w.ground(a,b)+1, h-1, 'wood')
        if abs(b-z) < 2 and a == u:
            w.paint(a, b, w.ground(a,b)+1, y+1, 'brick')
            w.paint(a, b, y+2, y+2, 'slab')
        if a == u-side*2 and b == z:
            w.paint(a, b, y+3, y+3, 'light')
    return True


def _plant(w, x, z):
    cells = [(x+i, z+j) for i in range(-3, 4) for j in range(-3, 4) if i*i+j*j <= 10]
    if any(p in w.roads or p not in w.surface for p in cells):
        return False
    y = w.ground(x, z)
    if any(w.get(a,h,b) != 'air' for a,b in cells for h in range(w.ground(a,b)+1,y+10)):
        return False
    for a,b in cells:
        top = y + 8 - int(hypot(a-x, b-z))
        w.paint(a, b, y+5, top, 'leaves')
    w.paint(x, z, y+1, y+5, 'wood')
    return True


def polish(world, doors, data):
    x, z = _axis(data)
    reserved = {(e['x']+e['dx']*d, e['z']+e['dz']*d)
                for e in doors for d in range(7)}
    if any(abs(a-x) <= 7 and abs(b-z) <= 3 for a,b in reserved):
        raise ValueError('门洞占用原入口')
    gate = _portal(world, x, z)
    trees = stalls = 0
    for index, v in enumerate(range(z+9, z+68, 8)):
        row = [a for a in range(x-9, x+10) if world.roads.get((a, v)) == 'walk']
        if not row:
            continue
        mid = round(sum(row)/len(row))
        for s in (-1, 1):
            if any(abs(a-mid-s*6) < 5 and abs(b-v) < 5 for a,b in reserved):
                continue
            if (index+s) % 4:
                stalls += _bay(world, mid, v, s, ('red','wood','brick')[(index+s) % 3])
            else:
                trees += _plant(world, mid+7*s, v)
        for a in row:
            y = world.ground(a, v)
            if world.get(a,y,v) == 'pavement':
                world.paint(a, v, y, y, 'stone')
    if not stalls:
        raise ValueError('南侧步行线未找到可布置的街沿')
    def eye(a,b):
        return (a+.5, world.ground(a,b)+4.55, b+.5, degrees(atan2(x-a,b-z)), -2)
    return dict(street=eye(*STREET), night=eye(-29,186), above=(x+24,103,z+46,-25,-39),
                report=dict(portal=gate, market_bays=stalls, trees=trees, center=[x,z]))
