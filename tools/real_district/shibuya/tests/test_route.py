import importlib.util
import json
import unittest

from tools.real_district import shibuya
from tools.real_district.shibuya.furnishings import furnish


class Corner:
    version = "fixture"
    low, high = -60, 60

    def __init__(self):
        self.cells = {}
        self.roads = {(x, z): "crossing" for x in range(-7, 8) for z in range(-7, 8) if abs(x - z) <= 1}
        self.roads.update({(x, z): "plaza" for x in range(7, 15) for z in range(8, 15)})
        self.roads.update({(x, -7): "walk" for x in range(-28, -7)})
        self.roads.update({(-7, z): "walk" for z in range(-25, -7)})
        self.entrances = [
            self.building("shop-1", (-17, -16, -13, -10), (-15, -10), (0, 1)),
            self.building("shop-2", (-27, -17, -21, -10), (-24, -10), (0, 1)),
            self.building("hall", (-19, -30, -9, -17), (-9, -22), (1, 0), upper=True),
        ]

    def get(self, x, y, z):
        return self.cells.get((x, y, z), "pavement" if y <= self.ground(x, z) else "air")

    def ground(self, x, z):
        return 0

    def paint(self, x, z, lower, upper, material):
        self.cells.update({(x, y, z): material for y in range(lower, upper + 1)})

    def building(self, name, bounds, door, outward, upper=False):
        x0, z0, x1, z1 = bounds
        room = {(x, z) for x in range(x0 + 1, x1) for z in range(z0 + 1, z1)}
        stairs = [(x, z) for x in range(-17, -9) for z in (-25, -24)] if upper else []
        height = 8 if upper else 4
        for x in range(x0, x1 + 1):
            for z in range(z0, z1 + 1):
                if (x, z) not in room:
                    self.paint(x, z, 1, height, "brick")
                if upper and (x, z) not in stairs:
                    self.paint(x, z, 4, 4, "wood")
                self.paint(x, z, height, height, "stone")
        return dict(id=name, x=door[0], y=1, z=door[1], dx=outward[0], dz=outward[1],
                    bounds=bounds, interior=sorted(room), floor_y=[0, 4] if upper else [0], stairs=stairs)


class RouteTest(unittest.TestCase):
    def test_diagonal_requires_connected_crossing(self):
        world = Corner()
        _, approach, across = shibuya._street(world)
        self.assertEqual(world.roads[approach[0][::2]], "plaza")
        self.assertGreaterEqual(min(abs(a - b) for a, b in zip(across[0][::2], across[-1][::2])), 5)
        for cell in [cell for cell in world.roads if cell[0] == 0]:
            del world.roads[cell]
        with self.assertRaises(ValueError):
            shibuya._street(world)

    def test_stair_run_reaches_the_upper_floor(self):
        world = Corner()
        entry = world.entrances[-1]
        stairs = dict(next(shibuya._steps(entry)))
        self.assertEqual(stairs[-10, 4, -25], "stair_e")

    @unittest.skipUnless(importlib.util.find_spec("tools.real_district.edits"), "requires district edits")
    def test_patch_walk_and_undo(self):
        from tools.real_district import edits

        world = Corner()
        base = dict(world.cells)
        patch, route = shibuya.design(world, world.entrances)
        self.assertEqual(world.cells, base)
        self.assertEqual(len(set(route["buildings"])), 3)
        json.dumps(route)
        self.assertGreater(edits.apply(world, patch), 0)
        self.assertEqual(edits.apply(world, patch), 0)
        path = route["path"]
        self.assertEqual(path[0], path[-1])
        self.assertIn("glass", {row["after"] for row in patch["changes"]})
        self.assertIn(5, {y for x, y, z in path})
        for (x, y, z), (xx, yy, zz) in zip(path, path[1:]):
            self.assertEqual(abs(x - xx) + abs(z - zz), 1)
            self.assertLessEqual(abs(y - yy), 1)
            self.assertNotEqual(world.get(xx, yy - 1, zz), "air")
            self.assertEqual(world.get(xx, yy, zz), "air")
            self.assertEqual(world.get(xx, yy + 1, zz), "air")
            if yy > y:
                self.assertEqual(world.get(xx, y, zz), shibuya.STAIRS[xx - x, zz - z])
            if yy < y:
                self.assertEqual(world.get(x, y - 1, z), shibuya.STAIRS[x - xx, z - zz])
        edits.apply(world, patch, reverse=True)
        for row in patch["changes"]:
            x, y, z = row["cell"]
            self.assertEqual(world.get(x, y, z), row["before"])


class FurnishingTest(unittest.TestCase):
    def test_collision_omits_the_whole_fixture(self):
        entry = {
            "id": "bldg_d47d8aa9-e4f5-4599-9d9a-bc129a12d6a8",
            "floor_y": [63],
            "interior": [(x, z) for x in range(28, 41) for z in range(-31, -16)],
        }

        def base(x, y, z):
            return "concrete" if y <= 63 else "air"

        full = furnish(entry, [], base)
        reserved = furnish(entry, [(30, 64, -25)], base)
        self.assertEqual(len(full), 52)
        self.assertEqual(len(reserved), 31)
        self.assertEqual({cell[2] for cell in full.keys() - reserved.keys()}, {-25})
        self.assertEqual(reserved[37, 65, -24], "light")
