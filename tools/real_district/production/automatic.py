"""从实际路网和入口布置普通街区，不套用其他地点的地标。"""
from heapq import nsmallest
from math import atan2, degrees, floor, hypot

from ..regions.pipeline import clear, inside


def view(eye, target):
    dx, dy, dz = (b-a for a, b in zip(eye, target))
    return (*eye, degrees(atan2(dx, -dz)), degrees(atan2(dy, hypot(dx, dz))))


def street(world):
    # 从中心附近的通行路面寻找连续视廊，优先选择人行道和两侧有立面的街道。
    candidates = nsmallest(320, ((x*x+z*z, x, z) for (x,z), k in world.roads.items()
                                if k == 'walk' and clear(world,x,world.ground(x,z)+1,z)))
    best = None
    for _, x, z in candidates[:320:5]:
        y = world.ground(x,z) + 2
        for dx, dz in ((0,1),(1,0),(1,1),(1,-1),(-1,1),(-1,-1),(-1,0),(0,-1)):
            score = length = 0
            for step in range(1, 49):
                a, b = x+step*dx, z+step*dz
                if ((a,b) not in world.surface or world.get(a,y,b) != 'air'
                        or world.get(a,y+1,b) != 'air'):
                    break
                length = step
                score += 2 if (a,b) in world.roads else 1
                if step % 5 == 0:
                    score += sum(world.get(a+n*dz,y+3,b-n*dx) != 'air' for n in (-8,8))
            if length >= 6 and (best is None or score > best[0]):
                best = score, view((x+.5,y+.35,z+.5), (x+.5+dx*length,y+length*.14,z+.5+dz*length))
    if not best:
        raise ValueError('没有通视的街景机位，请移动选区中心')
    return best[1]


def overhead(world, pose):
    x, y, z, *_ = pose
    for dx, dz in ((45,52),(-45,52),(42,-48),(-42,-48),(0,0)):
        a, b = x+dx, z+dz
        if not inside(world,a,b):
            continue
        for h in range(75,min(211,381-int(y)),15):
            if all(world.get(floor(a),yy,floor(b)) == 'air'
                   for yy in range(int(y+h)-3, int(y+h)+4)):
                return view((a,y+h,b),(x,y,z))
    raise ValueError('无法放置俯视镜头')


class Neighborhood:
    def __init__(self, spec):
        self.NAME = spec['name']
        self.CENTER = spec['center']

    def polish(self, world, doors, data):
        lights = 0
        for d in doors:
            x,y,z = d['x'], d['y'], d['z']
            for h in range(y+3,min(384,y+8)):
                if world.get(x,h,z) not in ('air','water','light'):
                    world.paint(x,z,h,h,'light')
                    lights += 1
                    break
        if not lights:
            raise ValueError('选区内缺少可布置门灯的沿街建筑')
        pose = street(world)
        return dict(street=pose, above=overhead(world,pose), night=pose, report=dict(lintels=lights))
