"""离线走查滚动版的跨任务组件、许可附件与最终归档。无需图形设备。"""
import json
import os
from pathlib import Path
import struct
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

from project_files import ROOT

sys.path.insert(0, str(ROOT / "client/native"))
try:
    import nightly
    import nightly_payload as data
finally:
    sys.path.pop(0)


def pe(dll=False, machine=0x8664):
    # 仅保留检查器要读的三个头字段。夹具不含指令，不可执行。
    raw = bytearray(128)
    raw[:2] = b"MZ"
    struct.pack_into("<I", raw, 60, 64)
    struct.pack_into("<4sH", raw, 64, b"PE\0\0", machine)
    struct.pack_into("<HH", raw, 86, 0x2000 if dll else 0, 0x20B)
    return bytes(raw)


def archive(path, values, prefix=""):
    with zipfile.ZipFile(path, "w") as z:
        for name, contents in values.items():
            z.writestr(prefix + name, contents)


class RollingTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        self.component = self.folder / "mw-native.zip"
        self.dest = self.folder / "客户端"
        self.dest.mkdir()
        self.identity = {"game": "a" * 64, "stamp": "20270102-aaaaaaaa", "run": "41",
                         "sample": False, "renderer": "b" * 64, "platform": "windows-x64"}
        self.client = pe() + self.identity["stamp"].encode()
        self.shader = b"shader fixture"
        self.key = data.digest(self.shader)
        self.path = f"native/.studio/renderer/{self.key}.spv"
        self.notices = nightly.notices()
        self.files = {}
        for name in ("default", "single", "stereo", "inspect"):
            layers = 2 if name in ("stereo", "inspect") else 1
            plan = {"format": "studio-renderer", "version": 2,
                    "resources": [{"name": "display", "semantic": "display", "layers": layers}],
                    "steps": [{"op": "compute", "kernel": {"module": self.key}}]}
            if name in ("single", "inspect"):
                plan["diagnostics"] = {"timing": True}
            self.files[f"native/{name}.ir.json"] = json.dumps(plan).encode()
        dll = pe(True) + b"".join(data.digest(v).encode() for v in self.files.values())
        self.files.update({data.DLL: dll, self.path: self.shader, **self.notices})
        self.refresh()
        (self.dest / data.EXE).write_bytes(self.client)
        index = nightly.index() + "\n其他随包组件\n"
        (self.dest / data.INDEX).write_bytes(index.replace("\n", "\r\n").encode())
        (self.dest / "BUILD.txt").write_text("build 20270102-aaaaaaaa commit " + "a" * 64 +
                                            "\nother sdk=1 sha256=" + "b" * 64 + "\n")

    def refresh(self, client=True):
        table = {key: data.digest(value) for key, value in self.files.items() if key != data.BUILD}
        if client:
            table[data.EXE] = data.digest(self.client)
        self.files[data.BUILD] = json.dumps({**self.identity, "sha256": table}).encode()

    def validate(self):
        return data.validate(self.files, self.client, self.identity, self.notices)

    def test_install_and_verify_real_directory_layout(self):
        self.refresh(client=False)
        archive(self.component, self.files)
        with patch.object(nightly, "identity", return_value=self.identity):
            nightly.install(self.component, self.dest)
            self.assertEqual((self.dest / self.path).read_bytes(), self.shader)
            self.assertFalse((self.dest / "native/sample").exists())
            receipt = data.read_json((self.dest / data.BUILD).read_bytes())
            self.assertEqual(receipt["sha256"][data.EXE], data.digest(self.client))
            with self.assertRaises(ValueError):
                nightly.install(self.component, self.dest)
            result = self.folder / "client.zip"
            files = {p.relative_to(self.dest).as_posix(): p.read_bytes()
                     for p in self.dest.rglob("*") if p.is_file()}
            files["assets/model"] = b"fixture"
            archive(result, files, "windows-x64/")
            nightly.check_archive(result)
            for bad in ("mw-native.zip", "old/MW_NATIVE.DLL", "mw_sky_sample.dll"):
                archive(result, {**files, bad: b"unwanted"}, "windows-x64/")
                with self.subTest(extra=bad), self.assertRaises(ValueError):
                    nightly.check_archive(result)
            files.pop(self.path)
            archive(result, files, "windows-x64/")
            with self.assertRaises(ValueError):
                nightly.check_archive(result)

    def test_wrong_run_client_or_license_before_install_writes_nothing(self):
        archive(self.component, self.files)
        with patch.object(nightly, "identity", return_value=self.identity):
            with self.assertRaisesRegex(ValueError, "摘要不符"):
                nightly.install(self.component, self.dest)
        self.refresh(client=False)
        self.component.unlink()
        archive(self.component, self.files)
        with patch.object(nightly, "identity", return_value=self.identity):
            for name in (data.EXE, "BUILD.txt", data.INDEX):
                target = self.dest / name
                original = target.read_bytes()
                target.write_bytes(b"wrong")
                with self.subTest(path=name), self.assertRaises(ValueError):
                    nightly.install(self.component, self.dest)
                self.assertFalse((self.dest / "native").exists())
                target.write_bytes(original)
            build = self.dest / "BUILD.txt"
            original = build.read_bytes()
            build.write_bytes(original + b"build other\n")
            with self.assertRaisesRegex(ValueError, "构建标记"):
                nightly.install(self.component, self.dest)
            build.write_bytes(original)
            self.identity["run"] = "42"
            with self.assertRaises(ValueError):
                nightly.install(self.component, self.dest)
            self.assertFalse((self.dest / "native").exists())

    def test_extra_binary_old_shader_undeclared_module_and_damaged_contents(self):
        for name in (data.DLL, data.GRANT, data.NOTICES, self.path, *data.PLANS):
            saved = self.files.pop(name)
            with self.subTest(missing=name), self.assertRaises(ValueError):
                self.validate()
            self.files[name] = saved
        for name in ("native/sample/mw_sky_sample.dll", "native/old.spv", "native/other.dll"):
            self.files[name] = pe(True)
            self.refresh()
            with self.subTest(extra=name), self.assertRaises(ValueError):
                self.validate()
            del self.files[name]
        self.files[self.path] = b"other shader"
        self.refresh()
        with self.assertRaises(ValueError):
            self.validate()
        self.files[self.path] = self.shader
        self.files[data.PLANS[0]] += b" "
        self.refresh()
        with self.assertRaisesRegex(ValueError, "计划与渲染库不匹配"):
            self.validate()
        plan = json.loads(self.files[data.PLANS[0]])
        plan["steps"][0]["op"] = "external"
        self.files[data.PLANS[0]] = json.dumps(plan).encode()
        self.files[data.DLL] += data.digest(self.files[data.PLANS[0]]).encode()
        self.refresh()
        with self.assertRaisesRegex(ValueError, "外部 Pass"):
            self.validate()

    def test_two_valid_plans_swapped_even_with_updated_receipt(self):
        first = "native/default.ir.json"
        for other in ("native/single.ir.json", "native/stereo.ir.json", "native/inspect.ir.json"):
            self.files[first], self.files[other] = self.files[other], self.files[first]
            self.refresh()
            with self.subTest(path=other), self.assertRaisesRegex(ValueError, "视图或诊断模式"):
                self.validate()
            self.files[first], self.files[other] = self.files[other], self.files[first]

    def test_same_name_is_not_same_client_or_library(self):
        self.client += b"newer"
        with self.assertRaises(ValueError):
            self.validate()
        self.client = pe(machine=0xAA64) + self.identity["stamp"].encode()
        self.refresh()
        with self.assertRaises(ValueError):
            self.validate()
        self.client = pe() + self.identity["stamp"].encode()
        self.files[data.DLL] = pe()
        self.refresh()
        with self.assertRaises(ValueError):
            self.validate()

    def test_path_conflicts_and_invalid_stamp(self):
        for bad in ("../x", "native/../x", "/native/extra", "NATIVE/MW_NATIVE.DLL",
                    "native/file:stream", "native\\other.dll"):
            # Windows 写 ZIP 时会自动将反斜杠替换成正斜杠，按实际归档字节模拟。
            entry = bad.replace("\\", "/")
            archive(self.component, {**self.files, entry: b"extra"})
            if entry != bad:
                raw = self.component.read_bytes().replace(entry.encode(), bad.encode())
                self.component.write_bytes(raw)
            with self.subTest(name=bad), self.assertRaises(ValueError):
                data.read_archive(self.component)
        with patch.dict(os.environ, {"MW_BUILD": "development"}):
            with self.assertRaisesRegex(ValueError, "MW_BUILD"):
                nightly.identity()

    def test_receipt_requires_release_and_the_same_source(self):
        for field, value in (("sample", True), ("platform", "linux"), ("renderer", "c" * 64),
                             ("game", "b" * 64), ("run", "9")):
            altered = {**self.identity, field: value}
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, field):
                data.validate(self.files, self.client, altered, self.notices)
        with self.assertRaisesRegex(ValueError, "字段重复"):
            data.read_json(b'{"run": "1", "run": "2"}')

    def test_notices_contain_pinned_credits_and_license_texts(self):
        body = self.notices[data.NOTICES].decode()
        self.assertIn("55f93686c01528224f448c19128836e7df245f72", body)
        self.assertIn("cd49c7cb430fbb298d981c1793c0d46348c4c9d5", body)
        self.assertIn("Permission is hereby granted", body)
        self.assertNotIn("Copyright (c) the authors of the package", body)
        self.assertIn("免费、不可撤销", nightly.index())
        self.assertIn("END OF TERMS AND CONDITIONS", body)
        self.assertEqual(self.notices[data.GRANT].decode(),
                         (ROOT / "client/native/renderer-license.md").read_text(encoding="utf8"))
