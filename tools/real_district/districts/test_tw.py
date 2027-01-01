from unittest import TestCase
from unittest.mock import patch

from tools.real_district.build import world as storage
from tools.real_district.districts import tw


class TaipeiTests(TestCase):
    def setUp(self):
        self.world = storage.World()
        colors = ("orange", "green", "purple")
        names = storage.NAMES + tuple(c for c in colors if c not in storage.NAMES)
        codes = {name: bytes([i]) for i, name in enumerate(names)}
        binding = patch.multiple(storage, NAMES=names, CODES=codes)
        binding.start()
        self.addCleanup(binding.stop)

    def _floor(self, x, z, category=None):
        self.world.surface[x, z] = 60
        self.world.paint(x, z, 60, 60, "pavement")
        if category:
            self.world.roads[x, z] = category

    def test_walk_arcade_keeps_door_and_outside_lane_clear(self):
        for x in range(159, 164):
            for z in range(-15, 19):
                self._floor(x, z, "walk" if x > 159 else None)
                if x == 159:
                    self.world.paint(x, z, 61, 65, "concrete")
        for z in (-1, 0, 1):
            self.world.paint(159, z, 61, 63, "air")
        door = {"x": 159, "z": 0, "dx": 1, "dz": 0}
        tw.polish(self.world, [door], {})
        self.assertEqual(self.world.get(160, 64, 0), "concrete")
        self.assertEqual(self.world.get(161, 64, 0), "gray")
        for x in range(159, 164):
            for y in (61, 62, 63):
                for z in (-1, 0, 1):
                    self.assertEqual(self.world.get(x, y, z), "air")
        self.assertEqual(self.world.get(160, 61, 7), "concrete")
        self.assertEqual(self.world.get(162, 61, 7), "air")
        self.assertEqual(self.world.get(160, 66, 10), "light")

    def test_exit_colors_only_touch_walk_top_and_avoid_water(self):
        x0, z0 = tw._EXIT
        for x in range(x0 - 8, x0 + 8):
            for z in range(z0 - 5, z0 + 5):
                self._floor(x, z, "walk")
        self.world.roads[x0 + 1, z0] = "water"
        views = tw.polish(self.world, [], {})
        colors = {self.world.get(x0, 60, z) for z in range(z0 - 4, z0 + 2)}
        self.assertEqual(colors, {"red", "orange", "yellow", "green", "blue", "purple"})
        self.assertEqual(self.world.get(x0 + 1, 60, z0), "pavement")
        self.assertEqual(self.world.get(x0, 61, z0), "air")
        self.assertEqual(set(views), {"street", "arcade", "night", "above"})
        self.assertEqual(views["night"], views["arcade"])
        self.assertGreater(views["above"][1], views["street"][1])

    def test_historic_hall_refinishes_existing_wall_and_leaves_windows(self):
        cx, cz = tw._HALL
        for x in range(cx - 4, cx + 5):
            for z in range(cz - 4, cz + 5):
                self._floor(x, z)
                self.world.paint(x, z, 61, 70, "concrete")
        self.world.paint(cx, cz - 4, 65, 65, "glass")
        ring = [(cx - 4, cz - 4), (cx + 5, cz - 4), (cx + 5, cz + 5), (cx - 4, cz + 5)]
        tw.polish(self.world, [], {"buildings": [{"ring": ring}]})
        self.assertEqual(self.world.get(cx, 63, cz - 4), "brick")
        self.assertEqual(self.world.get(cx, 64, cz - 4), "white")
        self.assertEqual(self.world.get(cx, 65, cz - 4), "glass")
        self.assertEqual(self.world.get(cx, 63, cz), "concrete")
