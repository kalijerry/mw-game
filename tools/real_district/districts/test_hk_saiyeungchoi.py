from unittest import TestCase

from tools.real_district.build.world import World
from tools.real_district.districts import hk_saiyeungchoi


class SaiYeungChoiTests(TestCase):
    def setUp(self):
        self.world = World()
        for x in range(-44, 55):
            for z in range(-54, 88):
                self.world.surface[x, z] = 60
                self.world.paint(x, z, 60, 60, "pavement")
        self.line = {"kind": "road", "line": [[-13.6, -48], [6, 50]]}
        axis = hk_saiyeungchoi._spine([self.line])
        for z, center in axis.items():
            for x in range(center - 4, center + 5):
                kind = "road" if abs(x - center) <= 2 else "walk"
                self.world.roads[x, z] = kind
            for side in (-1, 1):
                x = center + 5 * side
                self.world.paint(x, z, 61, 72, "concrete")
                self.world.paint(x, z, 61, 62, "glass")
        x = axis[21] + 5
        self.door = {"x": x, "z": 21, "dx": -1, "dz": 0, "stairs": [], "path": [(x, 21)]}
        self.world.paint(x, 21, 61, 63, "air")

    def test_sign_boxes_over_sidewalks_preserve_entrance_and_carriageway(self):
        roads = dict(self.world.roads)
        result = hk_saiyeungchoi.polish(self.world, [self.door], {"roads": [self.line]})
        self.assertEqual(set(result), {"street", "night", "above", "report"})
        self.assertGreater(result["report"]["sign_boxes"], 4)
        self.assertGreater(result["report"]["storefront_trim"], 4)
        self.assertGreater(result["above"][1], result["night"][1])
        self.assertEqual(self.world.roads, roads)
        for (x, z), kind in roads.items():
            if kind == "road":
                self.assertEqual(self.world.get(x, 64, z), "air")
                self.assertEqual(self.world.get(x, 66, z), "air")
        for x in (self.door["x"], self.door["x"] - 1):
            for y in range(61, 64):
                self.assertEqual(self.world.get(x, y, 21), "air")

    def test_off_street_facades_are_not_used_without_the_source_carriageway(self):
        unrelated = {"kind": "walk", "subclass": "pedestrian", "line": self.line["line"]}
        with self.assertRaisesRegex(ValueError, "缺可核对"):
            hk_saiyeungchoi.polish(self.world, [], {"roads": [unrelated]})

    def test_rejects_source_carriageway_when_a_usable_facade_is_missing(self):
        blank = World()
        blank.surface.update(self.world.surface)
        blank.roads.update(self.world.roads)
        with self.assertRaisesRegex(ValueError, "缺可用灯箱"):
            hk_saiyeungchoi.polish(blank, [], {"roads": [self.line]})
