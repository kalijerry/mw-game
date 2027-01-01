"""只检查到中心距离有机会入选的步行格，保留原坐标排序。"""
from heapq import nsmallest


def nearest_walks(world, clear, count):
    left, top, right, bottom = world.bounds
    # 先找中心附近的候选；只有外圈可能更近时才继续扩展。
    limit = max(-left, -top, right, bottom)
    radius = min(32, limit)
    prior = 0
    best = []
    while radius:
        def candidates():
            yield from best
            for z in range(max(-radius, top), min(radius+1, bottom)):
                start, end = max(-radius, left), min(radius+1, right)
                spans = ((start, end),)
                if prior and -prior <= z <= prior:
                    spans = ((start, min(end, -prior)), (max(start, prior+1), end))
                for low, high in spans:
                    for x in range(low, high):
                        if world.roads.get((x, z)) == 'walk' and clear(world, x, world.ground(x, z)+1, z):
                            yield x*x+z*z, x, z

        best = nsmallest(count, candidates())
        if radius == limit or (len(best) == count and best[-1][0] < (radius+1)**2):
            return best
        prior, radius = radius, min(2*radius, limit)
    return []
