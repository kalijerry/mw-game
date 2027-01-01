from math import floor
from unittest import TestCase

from tools.real_district.build.world import World
from tools.real_district.districts import gb


def corner():
    world = World()
    world.surface = {(x, z): 60 for x in range(-40, 41) for z in range(-40, 41)}
    arms = ((1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (1, -1))
    for dx, dz in arms:
        for i in range(1, 30):
            x, z = dx * i, dz * i
            for a, b in ((x + side, z) for side in range(-3, 4)):
                world.roads[a, b] = "walk" if i > 9 else "road"
    return world


class MonumentTest(TestCase):
    def test_seven_approaches_remain_connected_and_cameras_are_clear(self):
        world = corner()
        _, gates, partitions = gb._connections(world)
        result = gb.polish(world, [], {})
        self.assertEqual(result["report"]["pillar"], (0, 60, 0))
        self.assertEqual(world.get(0, 72, 0), "white")
        self.assertEqual(world.get(0, 71, 1), "yellow")
        _, after_gates, after_partitions = gb._connections(world)
        self.assertEqual(gates, after_gates)
        self.assertEqual(partitions, after_partitions)
        for name in ("street", "night"):
            x, y, z, yaw, _ = result[name]
            self.assertEqual(world.get(floor(x), floor(y), floor(z)), "air")
            self.assertIn((floor(x), floor(z)), world.roads)
            self.assertTrue(0 <= yaw < 360)

    def test_refuses_to_consume_existing_entrance_route(self):
        world = corner()
        door = dict(x=0, z=-4, dx=0, dz=1, path=[(0, z) for z in range(-4, 3)])
        result = gb.polish(world, [door], {})
        self.assertIsNone(result["report"]["pillar"])
        self.assertEqual(world.get(0, 61, 0), "air")

    def test_monument_keeps_existing_overhead_detail(self):
        world = corner()
        world.paint(0, -1, 70, 70, "wood")
        result = gb.polish(world, [], {})
        self.assertEqual(world.get(0, 70, -1), "wood")
        self.assertNotEqual(result["report"]["pillar"], (0, 60, 0))

    def test_street_pose_avoids_foreground_lamp_on_the_sightline(self):
        world = corner()
        world.paint(19, 19, 61, 64, "black")
        old_eye = (20.5, 62.45, 20.5)
        self.assertFalse(gb._ray(world, old_eye, (10.5, 62.45, 10.5), ()))
        result = gb.polish(world, [], {})
        actual_eye = result["street"][:3]
        self.assertNotEqual(actual_eye, old_eye)
        self.assertGreater(abs(actual_eye[0] - actual_eye[2]), 1)
