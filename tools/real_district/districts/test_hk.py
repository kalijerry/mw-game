from unittest import TestCase

from tools.real_district.build.world import World
from tools.real_district.districts import hk


class HillsideTests(TestCase):
    def _world(self, incline=False):
        world = World()
        for x in range(-8, 14):
            for z in range(-70, 8):
                y = 50 + (z + 70) // 4 if incline else 50
                world.surface[x, z] = y
                world.paint(x, z, y, y, "pavement")
                if x == 3:
                    world.roads[x, z] = "walk"
        return world

    def test_slope_converts_rises_and_preserves_headroom(self):
        world = self._world(incline=True)
        route = {"kind": "walk", "subclass": "steps", "line": [(3, -67), (3, -46)]}
        views = hk.polish(world, [], {"roads": [route]})
        self.assertEqual(world.get(3, 51, -67), "stair_s")
        self.assertEqual(world.get(3, 52, -67), "air")
        self.assertEqual(world.get(3, 56, -61), "gray")
        self.assertGreater(views["above"][1], views["street"][1])
        self.assertEqual(views["above"][1], world.ground(3, -56) + 42.5)
        self.assertEqual(world.surface[3, -47] - world.surface[3, -67], 5)

    def test_bridge_retains_four_free_road_cells_below_deck(self):
        world = self._world()
        for z in (-42, -41, -40):
            for x in range(-8, 14):
                world.roads[x, z] = "road"
        route = {"kind": "walk", "subclass": "footway", "bridge": True, "line": [(3, -56), (3, -28)]}
        hk.polish(world, [], {"roads": [route]})
        self.assertEqual(world.get(3, 55, -41), "gray")
        for y in range(51, 55):
            self.assertEqual(world.get(3, y, -41), "air")
        self.assertEqual(world.ground(3, -41), 50)
        self.assertEqual(world.roads[3, -41], "road")

    def test_split_bridge_uses_mapped_approaches_to_reach_ground(self):
        world = self._world()
        for z in range(-48, -37):
            world.roads[3, z] = "road"
        roads = [
            {"kind": "walk", "subclass": "footway", "bridge": True, "line": [(3, -48), (3, -38)]},
            {"kind": "walk", "subclass": "steps", "bridge": True, "line": [(3, -54), (3, -48)]},
            {"kind": "walk", "subclass": "steps", "bridge": True, "line": [(3, -38), (3, -30)]},
        ]
        views = hk.polish(world, [], {"roads": roads})
        self.assertIn("bridge", views)
        self.assertEqual(world.get(3, 55, -42), "gray")
        self.assertEqual(world.get(3, 51, -53), "stair_s")
        self.assertEqual(world.get(3, 51, -33), "stair_n")

    def test_route_stays_off_entrances_water_and_service_tunnels(self):
        world = self._world(incline=True)
        world.roads[3, -61] = "water"
        door = {"x": 1, "z": -50, "dx": 1, "dz": 0}
        roads = [{"kind": "walk", "subclass": "steps", "line": [(3, -67), (3, -30)]},
                 {"kind": "walk", "subclass": "steps", "tunnel": True, "line": [(6, -67), (6, -34)]}]
        hk.polish(world, [door], {"roads": roads})
        for x, z in ((3, -61), (3, -50), (6, -52)):
            self.assertEqual(world.get(x, world.ground(x, z), z), "pavement")
            self.assertEqual(world.get(x, world.ground(x, z) + 1, z), "air")

    def test_order_does_not_move_the_corridor_or_cameras(self):
        a, b = self._world(incline=True), self._world(incline=True)
        first = {"kind": "walk", "subclass": "steps", "line": [(3, -60), (3, -32)]}
        second = {"kind": "walk", "subclass": "steps", "line": [(3, -30), (3, -14)]}
        views_a = hk.polish(a, [], {"roads": [first, second]})
        views_b = hk.polish(b, [], {"roads": [second, first]})
        self.assertEqual(a.hashes(), b.hashes())
        self.assertEqual(views_a, views_b)
