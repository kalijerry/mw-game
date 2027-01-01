"""分圈搜索必须与全量欧氏距离排序完全一致。"""
from types import SimpleNamespace
from unittest import TestCase

from .nearby import nearest_walks


class NearestWalksTest(TestCase):
    def test_ties_spanning_rings_and_blocked_center(self):
        for bounds in [(-35,-100,35,100),(-120,-15,120,15),(-250,-250,250,250)]:
            l,t,r,b = bounds
            roads = {(x,z):'walk' for x in range(l,r,3) for z in range(t,b,5)}
            roads[0,0] = 'road'
            w = SimpleNamespace(roads=roads, bounds=bounds, ground=lambda x,z:64)
            for radius in [0,32,110]:
                def clear(w,x,y,z):
                    return x*x+z*z > radius**2 and (x-z)%3 != 0
                expected = sorted((x*x+z*z,x,z) for (x,z),kind in roads.items()
                                  if kind=='walk' and clear(w,x,65,z))
                for count in (1,320):
                    self.assertEqual(nearest_walks(w,clear,count),expected[:count])
