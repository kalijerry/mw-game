from unittest import TestCase

from tools.real_district.build.world import World
from tools.real_district.districts import cn


def plaza():
    world = World()
    for x in range(-20, 40):
        for z in range(8, 35):
            world.surface[x, z] = 64
            world.paint(x, z, 64, 64, 'pavement')
    return world


class GateTest(TestCase):
    def test_preserves_lane_and_floor(self):
        w = plaza()
        views = cn.polish(w, [], {'roads': [{'subclass': 'pedestrian'}]})
        self.assertEqual(views['report']['gate'], [3, 64, 21])
        for x in range(0, 7):
            for z in range(18, 25):
                self.assertEqual(w.get(x, 64, z), 'pavement')
                self.assertTrue(all(w.get(x, y, z) == 'air' for y in range(65, 69)))

    def test_rejects_existing_work_and_cross_traffic(self):
        w = plaza()
        before = w.hashes()
        w.roads[3, 14] = 'road'
        with self.assertRaises(ValueError):
            cn._gate(w, set())
        self.assertEqual(before, w.hashes())
        w.roads.clear()
        w.paint(3, 21, 66, 66, 'wood')
        with self.assertRaises(ValueError):
            cn._gate(w, set())
        self.assertEqual(w.get(3, 66, 21), 'wood')

    def test_does_not_guess_street(self):
        with self.assertRaises(ValueError):
            cn.polish(plaza(), [], {'roads': []})
