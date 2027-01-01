import unittest

from tools.real_district.districts import us_dumbo


class Grid:
    def __init__(self):
        self.surface = {(x, z): 63 for x in range(32, 168) for z in range(-30, 79)}
        self.roads = {(x, -15): "road" for x in range(35, 165)}
        self.cells = {}

    def ground(self, x, z):
        return self.surface[x, z]

    def get(self, x, y, z):
        return self.cells.get((x, y, z), "stone" if y <= self.surface.get((x, z), 0) else "air")

    def paint(self, x, z, low, high, material):
        for y in range(low, high + 1):
            self.cells[x, y, z] = material


def fixture():
    roads = [
        dict(kind="walk", line=[(70, 31), (78, 31)]),
        dict(kind="walk", line=[(122, 9), (130, 9)]),
        dict(kind="road", bridge=True, line=[(37, -129), (164, 169)]),
    ]
    center, axis, _ = us_dumbo._axes({"roads": roads})

    def footprint(key, low, high, width):
        local = ((low, -width), (high, -width), (high, width), (low, width))
        ring = [us_dumbo._project(center, axis, a, b) for a, b in local]
        return dict(id=key, ring=ring, height=25)

    return dict(roads=roads, buildings=[
        footprint(us_dumbo.ANCHORAGE, -23, 23, 21),
        footprint(us_dumbo.PIERS[0], -25, -22, 21),
        footprint(us_dumbo.PIERS[1], 22, 25, 21),
    ], reserved=[us_dumbo.ANCHORAGE, *us_dumbo.PIERS])


class DumboTest(unittest.TestCase):
    def test_arch_roof_and_deck_preserve_the_walk_under_both(self):
        world = Grid()
        data = fixture()
        out = us_dumbo.polish(world, [], data)
        self.assertEqual(set(out), {"street", "above", "night", "report"})
        self.assertGreater(out["report"]["arch_voxels"], 20_000)
        self.assertGreater(out["report"]["deck_columns"], 2_000)
        self.assertGreater(out["report"]["arch_lights"], 0)
        center, axis, _ = us_dumbo._axes(data)
        for step in range(-27, 28):
            x, z = us_dumbo._project(center, axis, step, 0)
            self.assertEqual(world.get(x, 64, z), "air")
            self.assertEqual(world.get(x, 65, z), "air")
            self.assertNotEqual(world.get(x, 63, z), "air")
        for x in range(35, 165):
            self.assertEqual(world.get(x, 64, -15), "air")
            self.assertEqual(world.get(x, 65, -15), "air")
        self.assertEqual(world.get(100, 88, 20), "asphalt")

    def test_missing_bridge_axis_or_reservation_stops_before_painting(self):
        world = Grid()
        data = fixture()
        data["roads"].pop()
        with self.assertRaisesRegex(ValueError, "桥梁轴线"):
            us_dumbo.polish(world, [], data)
        data = fixture()
        data["reserved"].remove(us_dumbo.ANCHORAGE)
        with self.assertRaisesRegex(ValueError, "预留"):
            us_dumbo.polish(world, [], data)
        self.assertEqual(world.cells, {})
