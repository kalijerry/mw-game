"""Checks of the sample machine rigs: closed loops, known tiles, parts inside their cells."""
import json
import unittest

try:
    import PIL  # noqa: F401
except ImportError as error:
    raise unittest.SkipTest("Pillow is not installed") from error

import rig_art
from gen_rigs import rigs
from pack_naval_tiles import tiles as naval_tiles
from pack_rig_tiles import tiles
from pack_tables import COMMITTED


def curves(group):
    for op in group.get("ops", []):
        for body in op.values():
            if "curve" in body:
                yield next(iter(op)), body["curve"]


def looks_same_after(solids, axis, pivot, deg):
    """Whether turning the solids about the axis by `deg` gives the same picture: every solid is
    either a drum around the axis or one of a ring of equal ones."""
    if deg % 360 == 0:
        return True
    rings, across = {}, [k for k in range(3) if k != "xyz".index(axis)]
    for solid in solids:
        turn = solid.get("turn")
        if (
            turn is None
            and "drum" in solid
            and solid["drum"]["axis"] == axis
            and [solid["drum"]["at"][k] for k in across] == [pivot[k] for k in across]
        ):
            continue
        if turn is None:
            shape = json.dumps({**solid, "turn": None}, sort_keys=True)
            rings.setdefault(shape, set()).add(0.0)
        elif turn["axis"] == axis and [turn["pivot"][k] for k in across] == [pivot[k] for k in across]:
            shape = json.dumps({**solid, "turn": None}, sort_keys=True)
            rings.setdefault(shape, set()).add(round(turn["deg"] % 360, 3))
        else:
            return False
    return all({round((d + deg) % 360, 3) for d in ring} == ring for ring in rings.values())


class RigTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rigs = rigs()

    def solids(self, include_lod=False):
        for name, rig in self.rigs.items():
            lists = (rig["groups"], rig.get("lod_mid", ()), rig.get("lod_far", ())) if include_lod else (rig["groups"],)
            for groups in lists:
                for group in groups:
                    for solid in group["solids"]:
                        yield name, rig, group, solid

    def test_every_tile_exists(self):
        used = {t for *_, s in self.solids(include_lod=True) for t in s["tex"].values()}
        block_textures = COMMITTED / "textures" / "block"
        packaged = {path.stem for path in block_textures.glob("*.png") if path.is_file()}
        ship_tiles = rig_art.tiles(rig_art.ART / "ships")
        embedded = {name for name, data in ship_tiles.items() if data}
        available = set(tiles()) | set(naval_tiles()) | embedded | packaged
        self.assertEqual(used - available, set())

    def test_key_times_rise_and_span_the_period(self):
        for name, rig in self.rigs.items():
            for group in rig["groups"]:
                for kind, curve in curves(group):
                    times = [t for t, _ in curve["keys"]]
                    self.assertEqual(times, sorted(times), f"{name} {kind}")
                    self.assertEqual(times[0], 0, f"{name} {kind}")
                    self.assertAlmostEqual(times[-1], curve["period"], msg=f"{name} {kind}")

    def test_swings_close_their_loop(self):
        """A swing ends where it began, or a whole number of equal parts further on."""
        for name, rig in self.rigs.items():
            for group in rig["groups"]:
                for op in group.get("ops", []):
                    swing = op.get("swing")
                    if swing and swing["curve"]["period"] >= 2 and "ore" not in str(group["solids"]):
                        keys = swing["curve"]["keys"]
                        off = round(keys[-1][1] - keys[0][1], 5)
                        self.assertTrue(looks_same_after(group["solids"], swing["axis"], swing["pivot"], off), f"{name}: {off}")

    def test_boxes_have_volume(self):
        for name, _, _, solid in self.solids(include_lod=True):
            if "box" in solid:
                b = solid["box"]
                self.assertTrue(all(b[k] < b[k + 3] for k in range(3)), f"{name}: {b}")

    def test_still_bodies_keep_to_their_footprint(self):
        """Trim may stand out by a finger's width; chimneys may rise above the top cell.
        An arm that is out only in one state may reach over a neighbour if it is trim, so nobody bumps into it."""
        painted = rig_art.files()  # 画师画的不查占格，导入时只给提示
        for name, rig, group, solid in self.solids():
            if name in painted or group.get("ops") or "box" not in solid or "turn" in solid:
                continue
            if group.get("when") and solid.get("use") == "trim":
                continue
            b, (w, _, d) = solid["box"], rig["size"]
            for lo, hi, cells in ((b[0], b[3], w), (b[2], b[5], d)):
                self.assertGreaterEqual(lo, -1, f"{name}: {b}")
                self.assertLessEqual(hi, cells * 16 + 1, f"{name}: {b}")


if __name__ == "__main__":
    unittest.main()
