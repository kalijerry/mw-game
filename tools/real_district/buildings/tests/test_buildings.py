from unittest import TestCase
from unittest.mock import patch

from tools.real_district.buildings import generate, height_plan


class World:
    low, high = -32, 32
    bounds = low, low, high, high

    def __init__(self, offset=0):
        self.offset = offset
        self.roads = {(x, z): "walk" for x in range(-31, 31) for z in (-2, -1)}
        self.blocks = {}

    def ground(self, x, z):
        return 61 + self.offset + x // 5 + z // 7

    def paint(self, x, z, start, end, material):
        assert self.low <= x < self.high and self.low <= z < self.high
        assert 0 <= start <= end < 384
        for y in range(start, end + 1):
            self.blocks[x, y, z] = material

    def get(self, x, y, z):
        return self.blocks.get((x, y, z), "stone" if y <= self.ground(x, z) else "air")


def rect(left, front, right, back):
    return [(left, front), (right, front), (right, back), (left, back)]


class BuildingsTest(TestCase):
    def test_folded_wall_stair_opening_and_ground_handoff(self):
        world = World()
        ring = [(-11, 0), (7, 0), (7, 8), (4, 8), (4, 14), (-11, 14)]
        building = dict(id="a", height=15, floors=3, ring=ring)
        entry, = generate(world, {"buildings": [building]})
        x, y, z = (entry[key] for key in ("x", "y", "z"))
        self.assertEqual((x, z, entry["dx"], entry["dz"]), (0, 0, 0, -1))
        self.assertEqual(y - 1, world.ground(x, z - 1))
        self.assertEqual(len(entry["stairs"]), 16)
        self.assertEqual(entry["bounds"], [-11, 0, 6, 13])
        for px in range(x - 1, x + 2):
            self.assertTrue(all(world.get(px, py, z) == "air" for py in range(y, y + 3)))
        self.assertTrue(all(world.get(sx, entry["floor_y"][1], sz) == "air"
                            for sx, sz in entry["stairs"]))
        self.assertNotIn((5, y + 2, 10), world.blocks)
        self.assertNotEqual(world.get(3, y + 2, 10), "air")
        self.assertEqual(world.get(-11, y - 2, 1), "concrete")
        self.assertEqual(world.get(0, y + 14, 3), "gray")
        self.assertFalse(any((px, pz) in world.roads for px, _, pz in world.blocks))

    def test_narrow_lot_missing_height_is_independent_of_world_datum(self):
        building = dict(id="narrow", ring=rect(9, 0, 14, 8), height=None, floors=None)
        self.assertEqual(height_plan(building), (5, 1, "footprint_width"))
        self.assertEqual(height_plan(dict(building, floors=4)), (17, 4, "floor_count"))
        self.assertEqual(height_plan(dict(building, height=-9999, floors=9999)),
                         (5, 1, "footprint_width"))
        for offset in (-8, 15):
            world = World(offset)
            entry, = generate(world, {"buildings": [building]})
            surface = entry["y"] - 1
            self.assertEqual(entry["floor_y"], [surface])
            self.assertEqual(entry["stairs"], [])
            self.assertNotEqual(world.get(11, surface + 5, 4), "air")
            self.assertEqual(world.get(11, surface + 6, 4), "air")

    def test_adjacent_plots_clip_and_leave_shared_wall_closed(self):
        world = World()
        world.roads.update({(x, 0): "walk" for x in range(-12, 12)})
        buildings = [dict(id="l", ring=rect(-38, 0, 0, 13), height=12),
                     dict(id="r", ring=rect(0, 0, 38, 13), height=12)]
        entries = generate(world, {"buildings": buildings})
        self.assertEqual({entry["id"] for entry in entries}, {"l", "r"})
        for x in (-1, 0):
            self.assertNotEqual(world.get(x, 66, 6), "air")
        self.assertFalse(any((x, z) in world.roads for x, _, z in world.blocks))
        other = World()
        other.roads.update(world.roads)
        self.assertEqual(generate(other, {"buildings": list(reversed(buildings))}), entries)
        self.assertEqual(other.blocks, world.blocks)

    def test_roof_outline_uses_setback_only_above_top_floor(self):
        world = World()
        building = dict(id="a", ring=rect(-11, 0, 7, 14), height=14, floors=3,
                        roof_ring=rect(-6, 3, 5, 12))
        entry, = generate(world, {"buildings": [building]})
        top_floor = entry["floor_y"][-1]
        self.assertNotEqual(world.get(-9, top_floor, 5), "air")
        self.assertEqual(world.get(-9, top_floor + 1, 5), "air")
        self.assertNotEqual(world.get(-6, top_floor + 1, 5), "air")

    def test_facade_inlays_keep_windows_wall_shape_and_walkable_route(self):
        data = {"buildings": [dict(id="art", ring=rect(-21, 0, 16, 18), height=26, floors=5)]}
        plain, decorated = World(), World()
        with patch("tools.real_district.buildings.decorate"):
            plain_entries = generate(plain, data)
        self.assertEqual(generate(decorated, data), plain_entries)
        self.assertEqual(plain.blocks.keys(), decorated.blocks.keys())
        changes = {cell: material for cell, material in decorated.blocks.items()
                   if plain.blocks[cell] != material}
        self.assertIn("light", changes.values())
        self.assertGreaterEqual(len(set(changes.values())), 3)
        self.assertTrue(all(plain.blocks[cell] not in {"air", "glass"} for cell in changes))
        self.assertEqual({z for _, _, z in changes}, {0})
        self.assertFalse({y for _, y, _ in changes} & set(plain_entries[0]["floor_y"]))
