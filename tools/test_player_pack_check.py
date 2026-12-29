"""Unit tests for tools/player_pack_check.py and tools/entity_model.py check (.zip)."""
import json
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest
import zipfile
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import player_pack_check
from rig_model_import import ModelError

ROOT = Path(__file__).resolve().parent.parent
SAMPLE = ROOT / "docs/guides/samples/sample_traveler.zip"


def _png(w=16, h=16):
    raw = b"".join(b"\x00" + b"\x1c\x98\xa8\xff" * w for _ in range(h))

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")


def _minimal_bbmodel(part_count=1, joint_count=0):
    bones = [
        {"uuid": "b-hips", "name": "hips", "origin": [0, 12.4, 0], "rotation": [0, 0, 0]},
        {"uuid": "b-torso", "name": "torso", "origin": [0, 13.2, 0], "rotation": [0, 0, 0]},
    ]
    joints = [{"uuid": f"j-{i}", "name": f"j_{i}", "origin": [0, 15, 0], "rotation": [0, 0, 0]} for i in range(joint_count)]
    faces = {f: {"uv": [0, 0, 16, 16], "texture": 0} for f in ("north", "south", "east", "west", "up", "down")}
    elems = [
        {"uuid": f"e-{i}", "name": f"p_{i}", "type": "cube", "from": [-1, 14, -1], "to": [1, 16, 1], "rotation": [0, 0, 0], "faces": faces}
        for i in range(part_count)
    ]
    torso_children = [e["uuid"] for e in elems] + [{"uuid": j["uuid"], "children": []} for j in joints]
    outliner = [{"uuid": "b-hips", "children": [{"uuid": "b-torso", "children": torso_children}]}]
    return {
        "meta": {"format_version": "5.0", "model_format": "free", "box_uv": False},
        "elements": elems,
        "groups": bones + joints,
        "outliner": outliner,
        "textures": [{"uuid": "t-0", "id": "0", "name": "coat.png"}],
    }


def _write_zip(path, entries):
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for name, content in entries.items():
            zf.writestr(name, content)


class PlayerPackCheckTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def _base_entries(self, **overrides):
        entries = {
            "meta.json": json.dumps({"name": "测试旅人", "author": "测试作者"}).encode("utf-8"),
            "model.bbmodel": json.dumps(_minimal_bbmodel()).encode("utf-8"),
            "textures/coat.png": _png(),
        }
        entries.update(overrides)
        return entries

    def test_sample_pack_passes_via_entity_model_cli(self):
        res = subprocess.run(
            [sys.executable, "-B", str(ROOT / "tools/entity_model.py"), "check", str(SAMPLE)],
            capture_output=True,
            text=True,
            check=True,
        )
        self.assertIn("可以导入", res.stdout)
        self.assertIn("12 个部件", res.stdout)

    def test_rejects_corrupt_missing_disallowed_and_overlimit_packs(self):
        corrupt = self.tmp / "corrupt.zip"
        corrupt.write_bytes(b"not a zip archive")
        with self.assertRaisesRegex(ModelError, "损坏"):
            player_pack_check.check_pack(corrupt)

        no_meta = self.tmp / "no_meta.zip"
        entries = self._base_entries()
        entries.pop("meta.json")
        _write_zip(no_meta, entries)
        with self.assertRaisesRegex(ModelError, "meta.json"):
            player_pack_check.check_pack(no_meta)

        no_png = self.tmp / "no_png.zip"
        entries = self._base_entries()
        entries.pop("textures/coat.png")
        _write_zip(no_png, entries)
        with self.assertRaisesRegex(ModelError, "贴图"):
            player_pack_check.check_pack(no_png)

        with_script = self.tmp / "with_script.zip"
        _write_zip(with_script, self._base_entries(**{"run.js": b"alert(1)"}))
        with self.assertRaisesRegex(ModelError, "不允许的文件"):
            player_pack_check.check_pack(with_script)

        traversal = self.tmp / "traversal.zip"
        _write_zip(traversal, self._base_entries(**{"../coat.png": _png()}))
        with self.assertRaisesRegex(ModelError, "不安全路径"):
            player_pack_check.check_pack(traversal)

        too_many_parts = self.tmp / "many_parts.zip"
        _write_zip(too_many_parts, self._base_entries(**{"model.bbmodel": json.dumps(_minimal_bbmodel(part_count=129)).encode()}))
        with self.assertRaisesRegex(ModelError, "部件数"):
            player_pack_check.check_pack(too_many_parts)

        too_many_joints = self.tmp / "many_joints.zip"
        _write_zip(too_many_joints, self._base_entries(**{"model.bbmodel": json.dumps(_minimal_bbmodel(joint_count=33)).encode()}))
        with self.assertRaisesRegex(ModelError, "关节数"):
            player_pack_check.check_pack(too_many_joints)

        bad_png = self.tmp / "bad_png.zip"
        _write_zip(bad_png, self._base_entries(**{"textures/coat.png": _png(16, 32)}))
        with self.assertRaisesRegex(ModelError, "正方形"):
            player_pack_check.check_pack(bad_png)

        reserved = self.tmp / "smith.zip"
        _write_zip(reserved, self._base_entries())
        with self.assertRaisesRegex(ModelError, "内置名"):
            player_pack_check.check_pack(reserved)

        bad_idat = self.tmp / "bad_idat.zip"
        ihdr = struct.pack(">IIBBBBB", 16, 16, 8, 6, 0, 0, 0)
        def _c(tag, body):
            return struct.pack(">I", len(body)) + tag + body + struct.pack(">I", zlib.crc32(tag + body) & 0xFFFFFFFF)
        broken_png = b"\x89PNG\r\n\x1a\n" + _c(b"IHDR", ihdr) + _c(b"IDAT", b"bad-zlib") + _c(b"IEND", b"")
        _write_zip(bad_idat, self._base_entries(**{"textures/coat.png": broken_png}))
        with self.assertRaisesRegex(ModelError, "IDAT"):
            player_pack_check.check_pack(bad_idat)

    def test_entity_model_zip_check_works_without_pillow(self):
        code = (
            "import runpy, sys; "
            f"sys.path.insert(0, {str(ROOT / 'tools')!r}); "
            "sys.modules['PIL'] = None; sys.modules['PIL.Image'] = None; "
            f"sys.argv = ['entity_model.py', 'check', {str(SAMPLE)!r}]; "
            f"runpy.run_path({str(ROOT / 'tools/entity_model.py')!r}, run_name='__main__')"
        )
        res = subprocess.run([sys.executable, "-B", "-c", code], capture_output=True, text=True, check=True)
        self.assertIn("可以导入", res.stdout)


if __name__ == "__main__":
    unittest.main()
