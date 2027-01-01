from unittest import TestCase

from tools.real_district.build.world import World
from tools.real_district.districts import de


def square():
    world = World()
    world.surface = {(x, z): 76 for x in range(-120, 121) for z in range(-90, 121)}
    for x in range(-19, 37):
        for z in range(-24, 17):
            world.roads[x, z] = "plaza"
    for x in range(-8, 1):
        for z in range(16, 70):
            world.roads[x, z] = "road"
    return world


RAIL = dict(kind="rail", **{"class": "rail"}, line=[[-107, 46], [82, 46]], bridge=True)
SECOND = dict(RAIL, line=[[-107, 57], [82, 57]], subclass="light_rail")
TRAM = dict(RAIL, line=[[-70, 20], [-25, -27]], subclass="tram", bridge=False)


class MarketTest(TestCase):
    def test_viaduct_preserves_the_road_and_protected_entries(self):
        world = square()
        door = dict(x=-21, z=50, dx=1, dz=0, path=[(-21, 50)])
        result = de.polish(world, [door], {"roads": [RAIL, SECOND, TRAM]})
        report = result["report"]
        self.assertEqual(report["rail_segments"], 2)
        self.assertGreater(report["support_cells"], 0)
        self.assertGreater(report["station_roof_cells"], 0)
        self.assertEqual(world.get(-4, 82, 46), "brick")
        self.assertTrue(all(world.get(-4, y, 46) == "air" for y in range(77, 82)))
        self.assertTrue(all(world.get(x, y, 50) == "air" for x in range(-21, -13)
                            for y in range(77, 82)))
        self.assertEqual(world.get(-4, 83, 51), "gray")
        self.assertTrue(report["market_stalls"])
        self.assertTrue(report["arch_lights"])
        for x, z in report["market_stalls"]:
            self.assertEqual(world.roads[x, z], "plaza")
            self.assertGreater(abs(z - 46), 10)

    def test_track_input_order_and_duplicates_do_not_affect_result(self):
        first = square()
        second = square()
        roads = [RAIL, SECOND, TRAM]
        self.assertEqual(de.polish(first, [], {"roads": roads}),
                         de.polish(second, [], {"roads": roads[::-1] + [RAIL]}))
        self.assertEqual(first.hashes(), second.hashes())

    def test_market_does_not_create_tracks_without_source(self):
        world = square()
        result = de.polish(world, [], {"roads": [TRAM]})
        self.assertIsNone(result["report"]["deck_y"])
        self.assertGreaterEqual(len(result["report"]["market_stalls"]), 3)
        self.assertEqual(world.get(-50, 83, 46), "air")

    def test_reserved_walk_zone_admits_edge_piers_without_blocking_source_path(self):
        world = square()
        for x in range(-104, 80):
            for z in range(42, 62):
                world.roads[x, z] = "walk"
        path = dict(kind="walk", line=[[-24, 37], [-24, 65]], subclass="footway")
        result = de.polish(world, [], {"roads": [RAIL, SECOND, path]})
        self.assertGreater(result["report"]["support_cells"], 0)
        self.assertTrue(all(world.get(-24, y, z) == "air" for z in range(43, 61)
                            for y in range(77, 82)))
        self.assertEqual(world.get(-24, 83, 46), "gray")

    def test_market_paving_joins_a_source_path_without_occupying_it(self):
        world = square()
        world.roads = {(x, -8): "walk" for x in range(-19, 37)}
        result = de.polish(world, [], {})
        self.assertGreater(result["report"]["market_paving"], 0)
        self.assertTrue(result["report"]["market_stalls"])
        self.assertTrue(all(world.get(x, 77, -8) == "air" for x in range(-19, 37)))
