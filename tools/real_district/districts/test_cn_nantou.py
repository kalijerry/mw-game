from unittest import TestCase

from tools.real_district.build.world import World
from tools.real_district.districts import cn_nantou as district


def geometry():
    ring = [[-41, 152], [-27, 152], [-27, 162], [-41, 162], [-41, 152]]
    roads = [dict(subclass='pedestrian', line=[[-35, 152], [-33, 162]], bridge=False)]
    return dict(buildings=[dict(id='south', ring=ring)], reserved=['south'], roads=roads)


class NantouTest(TestCase):
    def test_missing_source_or_stray_road(self):
        data = geometry()
        data['reserved'] = []
        with self.assertRaises(ValueError):
            district._axis(data)
        data = geometry()
        data['roads'][0]['line'].pop()
        with self.assertRaises(ValueError):
            district._axis(data)

    def test_gate_stays_open_over_grade(self):
        w = World()
        for x in range(-50, -12):
            for z in range(140, 233):
                y = 62 if z <= 155 else 61
                w.surface[x, z] = y
                w.paint(x, z, y, y, 'pavement')
                if abs(x+33) < 3:
                    w.roads[x, z] = 'walk'
        poses = district.polish(w, [], geometry())
        self.assertGreater(poses['report']['market_bays'], 0)
        for x in range(-35, -32):
            for z in range(154, 161):
                y = w.ground(x, z)
                self.assertTrue(all(w.get(x, y+h, z) == 'air' for h in (1, 2, 3)))
                self.assertNotEqual(w.get(x, y, z), 'air')

    def test_keep_entrances_clear(self):
        door = dict(x=-34, z=150, dx=0, dz=1)
        with self.assertRaisesRegex(ValueError, '入口'):
            district.polish(World(), [door], geometry())
