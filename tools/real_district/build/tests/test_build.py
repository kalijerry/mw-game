"""无地图网络和图形设备的制作回归。"""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from tools.real_district.build import cache, native
from tools.real_district.build.__main__ import KEY, changed, index, select, target, write
from tools.real_district.build.world import World


class BuildTests(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def test_negative_boundaries_and_ranges(self):
        world = World()
        for x in (-250, -17, -16, -1, 0, 15, 16, 249):
            world.paint(x, -1, 61, 66, "stone")
            world.paint(x, -1, 63, 64, "air")
            self.assertEqual(world.get(x, 62, -1), "stone")
            self.assertEqual(world.get(x, 63, -1), "air")
            self.assertEqual(world.get(x, 65, -1), "stone")
        with self.assertRaises(ValueError):
            world.paint(250, -1, 1, 2, "stone")
        with self.assertRaises(ValueError):
            world.paint(0, 0, -1, 1, "stone")

    def test_incremental_and_coverage(self):
        original = {f"{x}_{z}": "abc" for x in range(-16, 16) for z in range(-16, 16)}
        new = dict(original, **{"-1_0": "def"})
        self.assertEqual(changed(original, new), ["-1_0"])
        self.assertEqual(changed(new, new), [])
        new["16_0"] = new.pop("15_0")
        with self.assertRaises(ValueError):
            changed(original, new)

    def test_cached_content_and_corruption(self):
        path = self.root / "base.zip"
        old = World()
        old.paint(-3, 8, 0, 79, "metal")
        cache.store(path, old)
        new = World()
        cache.restore(path, new, old.hashes())
        self.assertEqual(new.get(-3, 79, 8), "metal")
        with self.assertRaises(ValueError):
            cache.restore(path, new, {"-1_0": "wrong"})

    def test_emitter_round_trip(self):
        # 线路也带 light 后缀，只有实际的灯块提供夜间光照。
        with patch("subprocess.check_output", return_value=b"rev\n1 4 0 base:vault_crystal_lamp\n"):
            out = native.snapshot("bridge", "world", [1, 4, 0, 1, 4, 0])
        self.assertEqual(out["blocks"], [[1, 4, 0, "light"]])

    def test_export(self):
        with patch("subprocess.check_output", return_value=b"rev\n-1 4 0 base:glass\n"):
            out = native.snapshot("bridge", "world", [-1, 4, 0, -1, 4, 0])
        self.assertEqual(out, {"version": "rev", "blocks": [[-1, 4, 0, "glass"]]})
        with patch("subprocess.check_output", return_value=b"rev\n0 0 0 base:unknown\n"):
            with self.assertRaises(ValueError):
                native.snapshot("bridge", "world", [0] * 6)

    def test_validate_before_pointer_change(self):
        for name in ["v1", "v2", "work"]:
            output = self.root / name
            world = output / "worlds" / "jp-shibuya"
            world.mkdir(parents=True)
            (world / "world.txt").write_text(name)
            write(output / "manifest.json", dict(format=KEY, published=name != "work",
                                                 files=index(world), documents={}))
        pointer = self.root / "district-current.json"
        select(self.root, "v2")
        select(self.root, "v1")
        (self.root / "v2/worlds/jp-shibuya/world.txt").write_text("changed")
        for name in ["work", "v2", "../elsewhere"]:
            with self.assertRaises(ValueError):
                select(self.root, name)
        self.assertEqual(json.loads(pointer.read_text())["version"], "v1")
        with self.assertRaises(ValueError):
            target(self.root, ".")
