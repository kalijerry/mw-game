"""小图和手写帧阶段报告，覆盖抽帧、逐帧与不可比输入。"""

import contextlib
import io
import tempfile
import unittest
from importlib.util import find_spec
from pathlib import Path

from compare_frames import main
from frame_report import check_pair, read_report, samples

CASES = ("still-idle", "turn-moving", "walk-moving", "edit-idle", "walk-debug",
         "still-inventory", "walk-inventory")
SIZE = (35, 18)


def report(frames=3, measured=0):
    head = f"""# 帧阶段基准

- 显卡：测试设备（离屏），界面 70×36，像素比 0.5，相机 [0, 2.5, -3]
- 每轮 {frames} 帧，共 2 轮。数字是各轮分位数的中位数，± 是各轮极差的一半，单位微秒。
"""
    for name in CASES:
        head += f"""
## {name}

可见区块 20，绘制调用 4，缓冲页 2

| 阶段 | P50 | ± | P99 | ± | 最大 |
|---|---:|---:|---:|---:|---:|
"""
        for phase in "准备合计 剔除 排序 批计划 写缓冲 场景合计 界面布局 界面网格化 界面上传 界面记录 界面合计 全部".split():
            head += f"| {phase} | 10.0 | 1.0 | 15.0 | 2.0 | 17.0 |\n"
        head += "| 整帧含显卡 | 20.0 | 2.0 | 31.0 | 3.0 | 42.0 |\n"
        if name == "edit-idle":
            if measured:
                head += "| 区块重传 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |\n"
            head += f"\n区块重传样本 {measured} / {frames * 2}，只统计发生重传的帧和轮次，未计入“全部”。\n"
    return head


class Folders(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.old, self.new = (Path(temp.name) / part for part in ("old", "new"))
        for folder in (self.old, self.new):
            folder.mkdir()

    def write(self, text):
        (self.new / "frame-bench.md").write_text(text, encoding="utf-8")
        return read_report(self.new)


class Reports(Folders):
    def test_match_metadata_and_samples(self):
        base = self.write(report())
        self.assertEqual(base.size, SIZE)
        self.assertNotIn("区块重传", base.scenes["edit-idle"].times)
        for other in (report(4), report(measured=1), report().replace("-3]", "3]"),
                      report().replace("离屏", "其他"), report().replace("0.5，相机", "1，相机")):
            with self.assertRaises(ValueError):
                check_pair(base, self.write(other))

    def test_reject_incomplete_or_invalid_reports(self):
        for old, new in (("walk-moving", "still-idle"), ("turn-moving", "turn"),
                         ("整帧含显卡", "全部"), ("界面记录", "界面上传"),
                         ("15.0", "9.0"), ("15.0", "NaN"), ("15.0", "-1.0"),
                         ("P99", "P95"), ("微秒", "毫秒"), ("0 / 6", "1 / 6"),
                         ("0 / 6", "0 / 7"), ("0 / 6", "7 / 6"), ("-3]", "NaN]")):
            with self.subTest(old=old, new=new), self.assertRaises(ValueError):
                self.write(report().replace(old, new))
        with self.assertRaisesRegex(ValueError, "缺少场景"):
            self.write(report().split("## walk-inventory")[0])

    def test_default_indices_and_short_rounds(self):
        for frames, expected in ((1, [0]), (2, [0, 1]), (300, [0, 150, 299])):
            folder = self.old / str(frames)
            folder.mkdir()
            for case in CASES:
                for i in expected:
                    (folder / f"{case}-{i}.png").touch()
            self.assertEqual(samples(folder, frames, [])["turn-moving"], expected)
            (folder / "turn-moving-0.png").unlink()
            with self.assertRaisesRegex(ValueError, "turn-moving-0.png"):
                samples(folder, frames, [])


@unittest.skipUnless(find_spec("PIL") and find_spec("numpy"), "图像对照需要 Pillow 和 numpy")
class Pictures(Folders):
    def prepare(self, frames=3, sequence=None):
        from PIL import Image

        for folder in (self.old, self.new):
            text = report(frames, 1)
            if folder == self.new:
                text = text.replace("31.0", "30.0")
            (folder / "frame-bench.md").write_text(text, encoding="utf-8")
            for name in CASES:
                indices = range(frames) if name == sequence else {0, frames // 2, frames - 1}
                for i in indices:
                    image = Image.new("RGBA", SIZE, (40, 40, 40, 255))
                    if name == "turn-moving":
                        image.putpixel((i % SIZE[0], 0), (255, 0, 0, 255))
                    image.save(folder / f"{name}-{i}.png", compress_level=0 if folder == self.old else 6)

    def run_tool(self, status, *args):
        output = io.StringIO()
        with contextlib.redirect_stdout(output), contextlib.redirect_stderr(output):
            code = main([str(self.old), str(self.new), *args])
        self.assertEqual(code, status, output.getvalue())
        return output.getvalue()

    def edit(self, file, box, color, old=False):
        from PIL import Image

        path = (self.old if old else self.new) / file
        with Image.open(path) as source:
            image = source.copy()
        image.paste(color, box)
        image.save(path)

    def test_equal_pixels_with_motion_and_different_encoding(self):
        self.prepare()
        out = self.run_tool(0, "--all-phases")
        self.assertIn("共对照 21 张，像素有差异 0 张", out)
        self.assertIn("20.0±2.0 / 31.0±3.0 / 42.0 → 20.0±2.0 / 30.0±3.0 / 42.0", out)
        self.assertIn("区块重传样本 1 / 6", out)
        self.assertIn("区块重传  0.0", out)
        self.assertIn("时序检查 2 对", out)
        self.assertNotIn("时序变化", out)

    def test_sparse_alpha_and_thin_edge(self):
        self.prepare(300)
        self.edit("still-idle-150.png", (34, 17, 35, 18), (40, 40, 40, 254))
        self.edit("walk-moving-299.png", (15, 0, 16, 16), (255, 40, 40, 255), old=True)
        out = self.run_tool(1)
        self.assertIn("变化 1 像素，峰值 1 在 (34, 17)", out)
        self.assertIn("最大块 (32, 16) 改变 1/6", out)
        self.assertIn("变化 16 像素，峰值 215", out)
        self.assertIn("向右 32 条，峰值 215 在 (14, 0)", out)
        self.assertIn("时序检查 0 对", out)
        self.assertNotIn("时序变化", out)

    def test_constant_bias_and_signed_temporal_reversal(self):
        self.prepare()
        for i in range(3):
            self.edit(f"still-idle-{i}.png", (0, 0, *SIZE), (41, 40, 40, 255))
            for old in (False, True):
                red = 255 if old == (i == 1) else 0
                self.edit(f"turn-moving-{i}.png", (4, 1, 5, 2), (red, 0, 0, 255), old)
        out = self.run_tool(1)
        self.assertIn("轮廓差分：无", out)
        self.assertNotIn("时序变化 still-idle", out)
        self.assertIn("时序变化 turn-moving 0→1：变化 1 像素，峰值 510 在 (4, 1)", out)
        self.assertIn("时序变化 turn-moving 1→2", out)

    def test_full_sequence_numeric_order_and_shared_hole(self):
        self.prepare(12, "walk-moving")
        args = ("--sequence", "walk-moving")
        self.edit("walk-moving-10.png", (0, 0, 1, 1), (0, 0, 0, 255))
        out = self.run_tool(1, *args)
        self.assertIn("时序变化 walk-moving 9→10", out)
        self.assertIn("时序变化 walk-moving 10→11", out)
        for folder in (self.old, self.new):
            (folder / "walk-moving-5.png").unlink()
        self.assertIn("walk-moving-5.png", self.run_tool(2, *args))

    def test_only_compare_consecutive_samples(self):
        self.prepare(4)
        self.edit("walk-moving-2.png", (2, 2, 3, 3), (0, 255, 0, 255))
        out = self.run_tool(1)
        self.assertIn("帧号 0、2、3", out)
        self.assertIn("时序检查 1 对", out)
        self.assertIn("时序变化 walk-moving 2→3", out)
        self.assertNotIn("时序变化 walk-moving 0→2", out)

    def test_wrong_time_unexpected_size_and_corrupt_image(self):
        from PIL import Image

        self.prepare()
        bad = self.new / "still-idle-0.png"
        extra = self.new / "still-idle-00.png"
        extra.write_bytes(bad.read_bytes())
        self.assertIn(extra.name, self.run_tool(2))
        extra.unlink()
        original = bad.read_bytes()
        Image.new("RGBA", (36, 18)).save(bad)
        self.assertIn("实际 (36, 18)", self.run_tool(2))
        for data in (original[:-1], original + original, original[:44] + b"\xff\xff" + original[46:], b""):
            bad.write_bytes(data)
            self.assertIn("无法核对截图", self.run_tool(2))
        bad.rename(self.new / "still-idle-3.png")
        self.assertIn("缺少 still-idle-0.png", self.run_tool(2))


if __name__ == "__main__":
    unittest.main()
