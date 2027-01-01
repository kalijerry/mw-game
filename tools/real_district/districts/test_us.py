import unittest

from tools.real_district.districts import us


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


class SohoTest(unittest.TestCase):
    def test_named_building_uses_real_outline_and_keeps_its_entry(self):
        world = Grid()
        for x in range(-120, -65):
            for z in range(-14, 45):
                world.surface[x, z] = 63
                if x < -94 or z < 14:
                    world.roads[x, z] = "walk"
        room = []
        for x in range(-94, -83):
            for z in range(14, 30):
                boundary = x in (-94, -84) or z in (14, 29)
                if not boundary:
                    room.append((x, z))
                for y in range(64, 79):
                    if not boundary or (z == 14 and -92 <= x <= -90 and y <= 66):
                        continue
                    world.paint(x, z, y, y, "brick")
        door = dict(id="spring-101", x=-91, y=64, z=14, dx=0, dz=-1, interior=room,
                    bounds=[-94, 14, -84, 29], object_bounds=[-94, 63, 14, -84, 79, 29],
                    floor_y=[63, 68, 73], stairs=[], path=[(-91, z) for z in range(14, 21)])
        data = {"buildings": [
            {"id": "background", "ring": [[-118, 14], [-108, 14], [-108, 30], [-118, 30]]},
            {"id": "spring-101", "ring": [[-94, 14], [-83, 14], [-83, 30], [-94, 30]]},
        ]}
        out = us.polish(world, [door], data)
        self.assertEqual(out["report"]["101 Spring"]["id"], "spring-101")
        self.assertGreater(out["report"]["101 Spring"]["facade"], 200)
        self.assertAlmostEqual(out["street"][1], 65.55)
        self.assertLess(out["above"][4], -40)
        self.assertEqual(out["report"]["101 Spring"]["display"], 4)
        for x in (-92, -91, -90):
            for z in (13, 14, 15):
                self.assertEqual(world.get(x, 64, z), "air")
                self.assertEqual(world.get(x, 65, z), "air")
        self.assertTrue(all(x >= -94 and z >= 14 for x, _, z in world.cells))
        self.assertIn("glass", world.cells.values())
        self.assertIn("metal", world.cells.values())


    def test_new_door_requires_a_flat_clear_foyer_and_sidewalk(self):
        world = Grid()
        for x in range(5, 15):
            for z in range(6, 13):
                world.surface[x, z] = 63
                if z <= 8:
                    world.roads[x, z] = "walk"
        footprint = {(x, z) for x in range(5, 15) for z in range(9, 13)}
        room = {(x, z) for x in range(6, 14) for z in range(10, 13)}
        profile = {"floor_y": [63, 67], "interior": room}
        for x in range(5, 15):
            world.paint(x, 9, 64, 67, "brick")
        world.surface.update({(x, 8): 62 for x in range(5, 15)})
        self.assertIsNone(us._shop_entry(world, profile, footprint, (9, 11), set()))
        self.assertEqual(world.get(9, 64, 9), "brick")
        world.surface[9, 8] = 63
        entry = us._shop_entry(world, profile, footprint, (9, 11), set())
        self.assertEqual((entry["x"], entry["z"], entry["dx"], entry["dz"]), (9, 9, 0, -1))
        self.assertEqual(world.get(9, 64, 9), "air")
        self.assertEqual(world.get(9, 65, 9), "air")
        self.assertEqual(world.get(9, 66, 9), "brick")
