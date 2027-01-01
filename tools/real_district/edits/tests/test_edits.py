import copy
import json
import unittest

from tools.real_district import edits
from tools.real_district.build.world import World


class Corner:
    def __init__(self, version, cells):
        self.version = version
        self.cells = dict(cells)

    def get(self, x, y, z):
        return self.cells.get((x, y, z), "air")

    def paint(self, x, z, y0, y1, material):
        self.assert_single(y0, y1)
        cell = (x, y0, z)
        if material == "air":
            self.cells.pop(cell, None)
        else:
            self.cells[cell] = material

    @staticmethod
    def assert_single(y0, y1):
        if y0 != y1:
            raise AssertionError("edits apply one cell per operation")


class DistrictEditsTest(unittest.TestCase):
    lamp, wall, stair, road, player = (0, 3, 0), (4, 2, 1), (5, 1, 1), (1, 0, 1), (20, 1, 20)
    old_object = {"id": "b1", "persistent_id": "verified-23", "bounds": [4, 0, 0, 8, 5, 4]}
    new_object = dict(old_object, id="b2")

    def setUp(self):
        self.old = {self.lamp: "light", self.wall: "stone", self.road: "asphalt", self.player: "wood"}
        self.manual = dict(self.old)
        del self.manual[self.lamp]
        self.manual.update({self.wall: "brick", self.stair: "wood", self.player: "light"})
        self.patch = edits.diff("2025", self.old, self.manual, [self.old_object], [-9, 0, -9, 9, 8, 9])

    def test_new_road_same_manual_work_undo_and_repeat(self):
        newer = self.old | {self.road: "pavement"}
        patch, conflicts = edits.rebase(self.patch, "2026", newer, [self.new_object])
        self.assertFalse(conflicts)
        self.assertEqual(patch["changes"][0]["operation"], "remove")
        world = Corner("2026", newer)
        self.assertEqual(edits.apply(world, json.loads(json.dumps(patch))), 3)
        self.assertEqual(edits.apply(world, patch), 0)
        self.assertEqual(world.cells, self.manual | {self.road: "pavement", self.player: "wood"})
        edits.apply(world, patch, reverse=True)
        self.assertEqual(world.cells, newer)

    def test_wall_conflict_and_disappearing_building_block_replay(self):
        newer = self.old | {self.wall: "concrete"}
        blocked, conflicts = edits.rebase(self.patch, "2026", newer, [self.new_object])
        self.assertEqual([row["reason"] for row in conflicts], ["overlapping-edits"])
        self.assertEqual(conflicts[0]["cell"], list(self.wall))
        world = Corner("2026", newer)
        with self.assertRaises(ValueError):
            edits.apply(world, blocked)
        self.assertEqual(world.cells, newer)

        newer.pop(self.wall)
        _, conflicts = edits.rebase(self.patch, "2026", newer)
        self.assertEqual([row["reason"] for row in conflicts], ["object-missing", "object-missing"])
        checked, conflicts = edits.rebase(self.patch, "2026", newer,
                                          choices={self.wall: "upstream", self.stair: {"value": "wood"}})
        self.assertFalse(conflicts)
        edits.apply(Corner("2026", newer), checked)

    def test_object_pairs_require_verified_unique_identity_and_unchanged_geometry(self):
        cases = [
            ([dict(self.new_object, id="new", bounds=[5, 0, 0, 9, 5, 4])], "object-geometry-changed"),
            ([self.new_object, dict(self.new_object, id="second")], "object-match-ambiguous"),
        ]
        for candidates, reason in cases:
            with self.subTest(reason=reason):
                _, conflicts = edits.rebase(self.patch, "2026", self.old, candidates)
                self.assertEqual({row["reason"] for row in conflicts}, {reason})
        unverified = copy.deepcopy(self.patch)
        del unverified["objects"][0]["persistent_id"]
        _, conflicts = edits.rebase(unverified, "2026", self.old, [self.old_object])
        self.assertEqual({row["reason"] for row in conflicts}, {"unverified-object-identity"})

    def test_converging_values_belong_to_new_base(self):
        newer = self.old | {self.wall: "brick"}
        patch, conflicts = edits.rebase(self.patch, "2026", newer, [self.new_object])
        self.assertFalse(conflicts)
        world = Corner("2026", newer)
        edits.apply(world, patch)
        edits.apply(world, patch, reverse=True)
        self.assertEqual(world.cells, newer)

    def test_apply_preflight_refuses_changed_cell_without_partial_edits(self):
        newer = self.old | {self.wall: "concrete"}
        world = Corner("2025", newer)
        with self.assertRaises(ValueError):
            edits.apply(world, self.patch)
        self.assertEqual(world.cells, newer)

    def test_apply_preflight_uses_rectangular_bounds(self):
        world = World('2025', bounds=(-40, -352, 40, 352))
        inside = (2, 3, 300)
        invalid = [(40, 0, 0), (0, 0, 352), (20, 384, 300)]
        for cell in invalid:
            patch = edits.diff('2025', {}, {inside: 'stone', cell: 'stone'})
            with self.subTest(cell=cell), self.assertRaisesRegex(ValueError, 'outside world'):
                edits.apply(world, patch)
            self.assertFalse(world.tiles)
        self.assertEqual(edits.apply(world, edits.diff('2025', {}, {inside: 'stone'})), 1)
        self.assertEqual(world.get(*inside), 'stone')
