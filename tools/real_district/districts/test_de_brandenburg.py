from unittest import TestCase

from tools.real_district.build.world import World
from tools.real_district.districts import de_brandenburg as gate


def square():
    world = World()
    world.surface = {(x, z): 64 for x in range(-100, 101) for z in range(-78, 79)}
    world.roads = {p: "plaza" for p in world.surface if abs(p[1]) <= 36}
    return world


ROAD = {"kind": "walk", "bridge": False, "line": [[-100, 0], [-5, 0], [6, 0], [100, 0]]}


class BrandenburgTest(TestCase):
    def test_twelve_columns_and_five_passable_corridors(self):
        world = square()
        result = gate.polish(world, [], {"roads": [ROAD]})
        self.assertEqual(result["report"]["doric_columns"], 12)
        self.assertEqual(result["report"]["passages"], 5)
        self.assertGreater(result["report"]["gate_cells"], 4000)
        self.assertEqual(result["report"]["road_bearing"], 90)
        for x in (-4, 4):
            for z in gate.PIERS:
                self.assertEqual(world.get(x, 72, z), "concrete")
        for z in gate.PORTALS:
            for x in range(-11, 12):
                self.assertTrue(all(world.get(x, y, z) == "air" for y in range(65, 68)))
        self.assertEqual(world.get(-2, 90, 0), "green")
        self.assertTrue({"street", "night", "above"} <= result.keys())

    def test_missing_east_approach_fails_without_painting(self):
        world = square()
        with self.assertRaisesRegex(ValueError, "源道路"):
            gate.polish(world, [], {"roads": [dict(ROAD, line=[[-100, 0], [-5, 0]])]})
        self.assertFalse(world.hashes())

    def test_reserved_door_and_existing_obstruction_are_rejected(self):
        world = square()
        door = {"x": 4, "z": -16, "dx": 1, "dz": 0, "path": [(4, -16)]}
        with self.assertRaisesRegex(ValueError, "通路冲突"):
            gate.polish(world, [door], {"roads": [ROAD]})
        self.assertFalse(world.hashes())
        world.paint(0, -7, 65, 65, "stone")
        initial = world.hashes()
        with self.assertRaisesRegex(ValueError, "通廊"):
            gate.polish(world, [], {"roads": [ROAD]})
        self.assertEqual(world.hashes(), initial)
