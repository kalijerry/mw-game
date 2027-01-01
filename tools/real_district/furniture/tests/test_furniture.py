from unittest import TestCase

from tools.real_district.furniture import generate


class World:
    low, high = -48, 48

    def __init__(self):
        self.roads = {(x, z): "road" if z < 1 else "walk"
                      for x in range(-28, 28) for z in range(-3, 5)}
        for x in range(-2, 3):
            self.roads[x, 0] = "crossing"
        self.blocks = {}

    def ground(self, x, z):
        return 60

    def paint(self, x, z, start, end, material):
        assert self.low <= x < self.high and self.low <= z < self.high
        assert 0 <= start <= end < 384
        for y in range(start, end + 1):
            self.blocks[x, y, z] = material

    def get(self, x, y, z):
        return self.blocks.get((x, y, z), "stone" if y <= self.ground(x, z) else "air")


def point(key, kind, x, z, **extra):
    return {"id": key, "kind": kind, "x": x, "z": z, **extra}


class FurnitureTest(TestCase):
    def test_sorting_and_duplicate_tile_edges_do_not_change_placement(self):
        points = [point("pole", "4200", -9.2, 1.1, direction=0),
                  point("rail", "2000", -6, 1),
                  point("signal", "4900", 3.6, 2), point("unknown", "other", 7, 2)]
        world = World()
        report = generate(world, {"furniture": points}, [])
        reshuffled = World()
        self.assertEqual(report, generate(reshuffled, {"furniture": points[::-1] + points[:1]}, []))
        self.assertEqual(reshuffled.blocks, world.blocks)
        self.assertEqual([r["id"] for r in report["unknown"]], ["unknown"])
        lamp = next(r for r in report["placed"] if r["id"] == "pole")
        self.assertEqual((lamp["dx"], lamp["dz"]), (0, -1))
        self.assertEqual(lamp["source_x"], -9.2)
        self.assertIn("light", world.blocks.values())

    def test_preserves_doorway_and_respects_manual_removal(self):
        world = World()
        entry = {"x": 3, "z": 5, "dx": 0, "dz": -1, "stairs": [(3, 7)], "path": [(3, 6)]}
        data = {"furniture": [point("door", "lamp", 3, 4), point("removed", "lamp", 8, 2)],
                "removed_furniture": ["removed"]}
        report = generate(world, data, [entry])
        self.assertEqual(report["adjusted"][0]["reason"], "entrance")
        self.assertEqual(report["skipped"][0]["reason"], "manual_removal")
        self.assertFalse(any(2 <= x <= 4 and -1 <= z <= 7 and y < 64
                             for x, y, z in world.blocks))

    def test_curb_rail_does_not_run_into_crossing_and_tree_does_not_enter_plot(self):
        world = World()
        plot = {"ring": [(6, 6), (16, 6), (16, 16), (6, 16)]}
        data = {"furniture": [point("rail", "rail", 3, 1), point("valid", "rail", -11, 1)],
                "vegetation": [point("tree", "tree", 8, 8), point("valid_tree", "tree", 20, 8)],
                "buildings": [plot]}
        report = generate(world, data, [])
        self.assertEqual({entry["id"] for entry in report["placed"]} & {"valid", "valid_tree"},
                         {"valid", "valid_tree"})
        feet = [(x, y, z) for (x, y, z), material in world.blocks.items()
                if material == "metal"]
        self.assertTrue(all(z == 1 and abs(x) >= 4 and y == 61 for x, y, z in feet))
        self.assertFalse(any(6 <= x < 16 and 6 <= z < 16 for x, _, z in world.blocks))

    def test_does_not_block_single_cell_footway(self):
        world = World()
        world.roads = {(x, 0): "walk" for x in range(-10, 10)}
        report = generate(world, {"furniture": [point("lamp", "lamp", 0, 0)]}, [])
        self.assertNotEqual(report["placed"][0]["z"], 0)
        self.assertEqual(report["adjusted"][0]["reason"], "sidewalk")

    def test_derived_lamps_are_limited_to_crossing_without_source_points(self):
        world = World()
        world.roads[0, -10] = "crossing"
        for x in range(-20, 21):
            for z in range(-18, -11):
                world.roads[x, z] = "walk"
        report = generate(world, {"furniture": []}, [])
        self.assertEqual(len(report["placed"]), 2)
        self.assertTrue(all(p["source"] == "derived_crossing" for p in report["placed"]))
        self.assertFalse(generate(World(), {"furniture": [point("unknown", "other", 0, 0)]}, [])
                         ["placed"])
