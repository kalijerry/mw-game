import unittest

from tools.real_district.districts import fr_tertre


class Grid:
    def __init__(self):
        self.surface, self.roads, self.cells = {}, {}, {}
        for x in range(-48, 35):
            for z in range(-28, 26):
                self.surface[x, z] = 63
                self.roads[x, z] = "road" if z in (-18, -17) else "walk"

    def ground(self, x, z):
        return self.surface[x, z]

    def get(self, x, y, z):
        return self.cells.get((x, y, z), "pavement" if y <= self.surface.get((x, z), 0) else "air")

    def paint(self, x, z, low, high, material):
        for y in range(low, high + 1):
            self.cells[x, y, z] = material


class TertreTest(unittest.TestCase):
    def test_artist_square_keeps_entrance_driveway_and_main_walk_clear(self):
        world = Grid()
        doors = [dict(x=-17, z=16, dx=0, dz=-1)]
        roads = [
            dict(kind="road", line=[(-48, -18), (34, -18)]),
            dict(kind="walk", line=[(-43, 0), (31, 0)]),
        ]
        out = fr_tertre.polish(world, doors, {"roads": roads})
        self.assertEqual(set(out), {"street", "above", "night", "report"})
        self.assertGreaterEqual(out["report"]["easels"], 6)
        self.assertGreaterEqual(out["report"]["awnings"], 2)
        self.assertGreater(out["report"]["lanterns"], 0)
        self.assertAlmostEqual(out["street"][1], 65.55)
        self.assertAlmostEqual(out["night"][1], 65.55)
        protected = fr_tertre._approaches(doors)
        self.assertTrue(all((x, z) not in protected for x, _, z in world.cells))
        self.assertTrue(all(z not in (-18, -17) for _, _, z in world.cells))
        for x in range(-36, 25):
            self.assertEqual(world.get(x, 64, 0), "air")
            self.assertEqual(world.get(x, 65, 0), "air")
        self.assertIn("light", world.cells.values())

    def test_missing_square_street_axis_stops_before_painting(self):
        world = Grid()
        with self.assertRaisesRegex(ValueError, "道路轴线"):
            fr_tertre.polish(world, [], {"roads": []})
        self.assertEqual(world.cells, {})
