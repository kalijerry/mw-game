from collections import deque
from unittest import TestCase

from tools.real_district.streets import generate


class World:
    low = -32
    high = 32

    def __init__(self):
        self.surface = {}
        self.roads = {}
        self.material = {}

    def paint(self, x, z, bottom, top, material):
        if bottom > top:
            raise AssertionError("inverted material span")
        if bottom == top:
            self.material[x, z] = material


def square(x0, z0, x1, z1):
    return [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]


class StreetTests(TestCase):
    def setUp(self):
        a, b, c, d = [(-32, -32, 11), (32, -32, 11), (32, 32, 31), (-32, 32, 31)]
        self.data = {
            "terrain": [(a, b, c), (a, c, d)],
            "roads": [{"ring": square(-32, -8, 32, 8)}, {"ring": square(-8, -32, 8, 32)},
                      {"kind": "road", "elevated": True, "ring": square(22, 18, 27, 26)}],
            "street_layout": {"plaza": square(7, 7, 17, 17),
                              "crossings": [((-9, -9), (9, 9), 4), ((-9, 9), (9, -9), 4)]},
        }
        self.world = World()
        self.report = generate(self.world, self.data)

    def test_sloped_terrain_interpolates_across_chunk_boundaries(self):
        self.assertEqual(self.report["terrain_gaps"], 0)
        self.assertEqual(len(self.world.surface), 64**2)
        self.assertEqual((self.report["surface_min"], self.report["surface_max"]), (59, 79))
        self.assertEqual(self.world.surface[-17, 17], 74)
        self.assertEqual(self.world.surface[-16, 17], 74)
        self.assertEqual(self.world.surface[16, 17], 74)

    def test_both_diagonals_are_flat_and_reach_three_corners_and_plaza(self):
        start = (9, 10)
        elevation = self.world.surface[start]
        queue = deque([start])
        visited = {start}
        while queue:
            x, z = queue.popleft()
            for cell in ((x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)):
                if (cell not in visited and self.world.roads.get(cell) in ("plaza", "crossing", "walk")
                        and self.world.surface[cell] == elevation):
                    visited.add(cell)
                    queue.append(cell)
        self.assertTrue({(-9, -9), (-9, 9), (9, -9), (9, 9)} <= visited)
        self.assertIn("white", self.world.material.values())
        self.assertIn("gray", self.world.material.values())

    def test_road_grade_and_elevated_road(self):
        self.assertNotIn((24, 20), self.world.roads)
        self.assertEqual(self.world.material[24, 20], "grass")
        for x, z in self.world.roads:
            for cell in ((x + 1, z), (x, z + 1)):
                if cell in self.world.roads:
                    self.assertLessEqual(abs(self.world.surface[x, z] - self.world.surface[cell]), 1)

    def test_missing_triangles_are_diagnosed(self):
        with self.assertRaisesRegex(ValueError, "unsampled"):
            generate(World(), {**self.data, "terrain": self.data["terrain"][:1]})
