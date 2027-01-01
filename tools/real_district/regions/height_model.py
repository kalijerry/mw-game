"""由同尺度邻域估高。推定值不会进入邻居样本。"""
from collections import defaultdict
from dataclasses import dataclass
from math import floor, hypot, log
from statistics import median


RADIUS = 90


@dataclass(frozen=True)
class Shape:
    x: float
    z: float
    width: float
    area: float
    clipped: bool

    @classmethod
    def of(cls, geometry, bounds=(-250, -250, 250, 250)):
        left, top, right, bottom = geometry.bounds
        center = geometry.centroid
        x0, z0, x1, z1 = bounds
        clipped = left <= x0 + 0.001 or top <= z0 + 0.001 or right >= x1 - 0.001 or bottom >= z1 - 0.001
        return cls(center.x, center.y, min(right - left, bottom - top), geometry.area, clipped)

    @property
    def fallback(self):
        return 5 if self.width < 6 else 9 if self.width < 12 else 13

    @property
    def bucket(self):
        return floor(self.x / RADIUS), floor(self.z / RADIUS)


class Neighbors:
    def __init__(self, shapes, heights):
        self.grid = defaultdict(list)
        for key, height in heights.items():
            shape = shapes[key]
            if not shape.clipped:
                self.grid[shape.bucket].append((key, shape, height))

    def predict(self, key, shape):
        fallback = shape.fallback
        if shape.clipped:
            return fallback, []
        bx, bz = shape.bucket
        nearby = []
        for x in range(bx - 1, bx + 2):
            for z in range(bz - 1, bz + 2):
                for other, sample, height in self.grid.get((x, z), ()):
                    if other == key:
                        continue
                    distance = hypot(sample.x - shape.x, sample.z - shape.z)
                    width = abs(log(sample.width / shape.width))
                    area = abs(log(sample.area / shape.area))
                    if distance <= RADIUS and width <= log(1.8) and area <= log(2.5):
                        nearby.append((distance / RADIUS + width + area / 2, other, height))
        nearby = sorted(nearby)[:8]
        if len(nearby) < 3:
            return fallback, []
        middle = median(sample[2] for sample in nearby)
        tolerance = max(4, middle * 0.25)
        support = [(other, height) for _, other, height in nearby
                   if abs(height - middle) <= tolerance]
        if len(support) < max(3, len(nearby) // 2 + 1):
            return fallback, []
        # 缺测轮廓没有楼层证据时，不凭邻楼复制高层塔楼。
        cap = max(fallback + 8, fallback * 2)
        return round(min(cap, max(5, median(h for _, h in support)))), support
