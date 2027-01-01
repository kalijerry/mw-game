from unittest import TestCase

from tools.real_district.build.world import World
from tools.real_district.districts import tw_dihua


class DihuaTests(TestCase):
    def setUp(self):
        self.world = World()
        for x in range(-48, 49):
            for z in range(-50, 106):
                self.world.surface[x, z] = 64
                self.world.paint(x, z, 64, 64, "pavement")
        self.road = {"kind": "road", "line": [[-13.4, -45], [0, 67]]}
        axis = tw_dihua._axis([self.road])
        for z, center in axis.items():
            for x in range(center - 3, center + 4):
                kind = "road" if abs(x - center) <= 1 else "walk"
                self.world.roads[x, z] = kind
            for side in (-1, 1):
                x = center + 4 * side
                self.world.paint(x, z, 65, 71, "concrete")
                self.world.paint(x, z, 65, 66, "glass")
        x = axis[37] + 4
        self.door = {"x": x, "z": 37, "dx": -1, "dz": 0, "stairs": [], "path": [(x, 37)]}
        self.world.paint(x, 37, 65, 67, "air")

    def test_wood_eaves_lights_and_textiles_preserve_the_entry_and_road(self):
        before = dict(self.world.surface)
        result = tw_dihua.polish(self.world, [self.door], {"roads": [self.road]})
        self.assertEqual(set(result), {"street", "night", "above", "report"})
        self.assertGreater(result["report"]["canopy_cells"], 5)
        self.assertGreater(result["report"]["lamps"], 2)
        self.assertGreater(result["report"]["textile_windows"], 2)
        self.assertLess(result["above"][-1], 0)
        self.assertEqual(self.world.surface, before)
        for (x, z), kind in self.world.roads.items():
            if kind == "road":
                self.assertEqual(self.world.get(x, 65, z), "air")
                self.assertEqual(self.world.get(x, 68, z), "air")
        for dx in (-1, 0):
            for y in (65, 66, 67, 68):
                self.assertEqual(self.world.get(self.door["x"] + dx, y, 37),
                                 "concrete" if not dx and y == 68 else "air")

    def test_market_uses_only_clear_setbacks_and_keeps_sidewalk_access(self):
        market = World()
        market.roads.update(self.world.roads)
        market.surface.update(self.world.surface)
        for x, z in market.surface:
            market.paint(x, z, 64, 64, "pavement")
        axis = tw_dihua._axis([self.road])
        blocked = {(axis[30] - dx, z) for dx in range(7, 14) for z in range(29, 37)}
        lights, planters = tw_dihua._cloth_market(market, axis, blocked)
        self.assertGreater(len(lights), 3)
        self.assertLessEqual(planters, 5)
        for x, y, z in lights:
            self.assertEqual(market.get(x, y, z), "light")
            self.assertIn(market.get(x, y + 1, z), {"red", "orange", "green", "blue"})
        for x, z in blocked | market.roads.keys():
            for y in range(65, 70):
                self.assertEqual(market.get(x, y, z), "air")

    def test_parallel_or_perpendicular_unrelated_segments_do_not_select_the_street(self):
        invalid = [{"kind": "road", "line": [[30, -40], [44, 75]]},
                   {"kind": "road", "line": [[-50, 0], [50, 0]]}]
        for line in invalid:
            with self.assertRaisesRegex(ValueError, "缺可核对"):
                tw_dihua.polish(self.world, [], {"roads": [line]})

    def test_report_rejects_a_source_axis_without_buildable_frontage(self):
        blank = World()
        blank.surface.update(self.world.surface)
        blank.roads.update(self.world.roads)
        with self.assertRaisesRegex(ValueError, "立面缺可用"):
            tw_dihua.polish(blank, [], {"roads": [self.road]})
