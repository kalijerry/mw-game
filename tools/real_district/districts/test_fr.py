import unittest

from tools.real_district.districts import fr


class Grid:
    def __init__(self):
        self.surface, self.roads, self.cells = {}, {}, {}

    def ground(self, x, z):
        return self.surface[x, z]

    def get(self, x, y, z):
        return self.cells.get((x, y, z), "stone" if y <= self.surface.get((x, z), 0) else "air")

    def paint(self, x, z, low, high, material):
        for y in range(low, high + 1):
            self.cells[x, y, z] = material


class ParisTest(unittest.TestCase):
    def setUp(self):
        self.world = Grid()
        for x in range(-45, 10):
            for z in range(-60, 5):
                self.world.surface[x, z] = 60
                self.world.roads[x, z] = "walk"
        for x in range(35, 60):
            for z in range(-155, -86):
                deck = 43 <= x <= 51
                self.world.surface[x, z] = 60 if deck else 54
                self.world.roads[x, z] = "road" if deck else "water"
                if deck:
                    self.world.paint(x, z, 55, 59, "air")
        self.roads = [{"kind": "road", "bridge": True, "line": [[47, -153], [47, -89]]}]
        self.doors = [{"x": -25, "z": -8, "dx": 0, "dz": -1}]

    def test_fountain_has_contained_water_and_keeps_the_entrance_clear(self):
        view = fr.polish(self.world, self.doors, {"roads": self.roads})
        self.assertGreater(view["report"]["fountain_voxels"], 400)
        self.assertEqual(set(view), {"street", "above", "report"})
        self.assertAlmostEqual(view["street"][1], 62.55)
        self.assertLess(view["above"][4], -45)
        water = {cell for cell, mat in self.world.cells.items() if mat == "water"}
        self.assertGreater(len(water), 30)
        for x, y, z in water:
            self.assertTrue(all(self.world.get(x + dx, y, z + dz) in {"water", "stone"}
                                for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))))
        self.assertTrue(all((x, z) not in fr._door_clearance(self.doors)
                            for x, _, z in self.world.cells))
        red_y = {y for (_, y, _), material in self.world.cells.items() if material == "red"}
        self.assertGreaterEqual(len(red_y), 10)

    def test_bridge_keeps_the_through_lane_and_three_openings(self):
        view = fr.polish(self.world, [], {"roads": self.roads})
        self.assertGreater(view["report"]["bridge_edges"], 100)
        self.assertEqual(self.world.get(47, 61, -121), "air")
        for z in (-141, -121, -101):
            self.assertEqual(self.world.get(43, 57, z), "air")
            self.assertEqual(self.world.get(43, 61, z), "stone")
        self.assertEqual(self.world.get(43, 57, -131), "stone")
        self.assertEqual(self.world.get(42, 55, -121), "air")
