from math import floor, hypot
from unittest import TestCase

from tools.real_district.build.world import World
from tools.real_district.districts import gb_towerbridge as bridge


ROAD = {"kind": "road", "bridge": True, "line": [[-31, 74], [12, -30], [44, -107], [86, -208]]}


def river():
    world = World()
    for x in range(-155, 151):
        for z in range(-215, 151):
            road = min(bridge._distance((x, z), a, b)
                       for a, b in zip(ROAD["line"], ROAD["line"][1:])) <= 7
            wet = -145 <= z < 3 and not road
            world.surface[x, z] = 59 if wet else 64
            if road or wet:
                world.roads[x, z] = "road" if road else "water"
            world.paint(x, z, world.surface[x, z], world.surface[x, z], "water" if wet else "stone")
    return world


class TowerBridgeTest(TestCase):
    def test_drawbridge_and_two_upper_walkways_with_clear_road(self):
        world = river()
        result = bridge.polish(world, [], {"roads": [ROAD]})
        report = result["report"]
        self.assertEqual(report["towers"], 2)
        self.assertEqual(report["upper_walkways"], 2)
        self.assertEqual(report["stair_cells"], 34)
        self.assertEqual(report["landing_cells"], 15)
        length, _, point = bridge._reference({"roads": [ROAD]})
        for i in range(-35, round(length) + 35):
            x, z = point(i, 0)
            self.assertTrue(all(world.get(x, y, z) == "air" for y in range(65, 68)))
        for across in (-8, 8):
            x, z = point(length / 2, across)
            self.assertIn(world.get(x, 98, z), {"gray", "glass"})
            self.assertEqual(world.get(x, 99, z), "air")
        self.assertTrue({"street", "night", "above"} <= result.keys())
        self.assertGreater(report["bridge_lights"], 0)
        x, y, z, _, _ = result["night"]
        distance = hypot(x - bridge.SOUTH[0] - .5, z - bridge.SOUTH[1] - .5)
        self.assertTrue(25 <= distance <= 35)
        self.assertIn(world.roads[floor(x), floor(z)], bridge.AXIAL)
        self.assertEqual(world.get(floor(x), floor(y), floor(z)), "air")

    def test_bridge_must_be_present_at_both_anchors(self):
        world = World()
        unrelated = dict(ROAD, line=[[70, 5], [72, -35]])
        with self.assertRaisesRegex(ValueError, "配准"):
            bridge.polish(world, [], {"roads": [unrelated]})
        self.assertFalse(world.hashes())

    def test_missing_roadway_fails_before_building(self):
        world = river()
        length, _, point = bridge._reference({"roads": [ROAD]})
        world.roads[point(length / 2, 0)] = "water"
        hashes = world.hashes()
        with self.assertRaisesRegex(ValueError, "源桥面"):
            bridge.polish(world, [], {"roads": [ROAD]})
        self.assertEqual(world.hashes(), hashes)
