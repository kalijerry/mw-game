"""用手写小样本核对打光差分、异常输入和移动截图。"""

import json
import shutil
import tempfile
import unittest
from importlib.util import find_spec
from pathlib import Path

from gpu_light_report import VARIANTS, distribution, report, summarize, validate


def fixture():
    def series(name):
        values = [2, 12, 8] if name == "baseline" else [6, 7, 1]
        frames = [{"frame": i, "round": 0, "light_ms": v, "gpu_ms": v + 1, "cpu_ms": 1,
                   "passes_ms": {"light": v, "post": 1}} for i, v in enumerate(values)]
        return {"station": "walk", "variant": name, "memory_bytes": 512, "frames": frames}

    return {"schema": "mw-game/gpu-light-bench/v1", "size": [3, 2], "scale": 1,
            "driver_info": "", "tier": "top", "glow": False, "framegen": False, "compat": False,
            "upscale": None, "tile_size_requested": None, "stations": {"walk": {}}, "render_size": [3, 2],
            "driver": "测试", "build": "1", "warmup": 1, "samples": 3, "rounds": 1, "adapter": "测试设备", "backend": "离屏",
            "series": [series(name) for name in VARIANTS]}


class LightReport(unittest.TestCase):
    def test_pair_then_sort(self):
        rows = fixture()["series"]
        result = summarize(rows[1], rows[0]["frames"], 3)
        # 逐帧差 -4、5、7，中位数为 5。分别取中位数再减会得到 2。
        self.assertEqual(result["baseline_minus_variant"]["light_ms"]["round_p50"], [5])
        self.assertEqual(result["gpu_slowest_1pct_mean_ms"], 8)
        self.assertEqual(distribution(range(1, 101)), {"p50": 50, "p95": 95, "p99": 99})

    def test_no_partial_or_stale_series(self):
        for mutate in (lambda rows: rows.pop(), lambda rows: rows.append(rows[0]),
                       lambda rows: rows[0]["frames"].reverse(),
                       lambda rows: rows[0]["frames"][0].update(light_ms=float("nan")),
                       lambda rows: rows[0]["frames"][0].update(passes_ms={})):
            data = fixture()
            mutate(data["series"])
            with self.assertRaises(ValueError):
                validate(data)

    @unittest.skipUnless(find_spec("PIL") and find_spec("numpy"), "需安装截图对照依赖")
    def test_moving_pair(self):
        from PIL import Image

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "gpu-light-bench.json").write_text(json.dumps(fixture()), encoding="utf-8")
            (root / "walk").mkdir()
            for variant in VARIANTS:
                for i in range(3):
                    image = Image.new("RGBA", (3, 2), (i, i, i, 255))
                    if variant != "baseline" and i == 1:
                        image.putpixel((2, 1), (0, 1, 41, 255))
                    image.save(root / "walk" / f"{variant}-{i:03}.png")
            ref = root / "old"
            shutil.copytree(root / "walk", ref / "walk")
            shutil.copyfile(root / "gpu-light-bench.json", ref / "gpu-light-bench.json")
            Image.new("RGBA", (3, 2), (1, 0, 0, 255)).save(ref / "walk" / "baseline-000.png")
            report(root, ref)
            data = json.loads((root / "gpu-light-report.json").read_text(encoding="utf-8"))
            station = data["stations"]["walk"]
            self.assertEqual(station["baseline_images"][0]["changed_pixels"], 6)
            self.assertEqual(station["reference_minus_current"]["light_ms"]["p95"], 0)
            invalid = dict(fixture(), scale=0.5)
            (ref / "gpu-light-bench.json").write_text(json.dumps(invalid), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "scale"):
                report(root, ref)
            items = data["stations"]["walk"]["images"]
            self.assertEqual(len(items), 15)
            self.assertEqual(items[0]["changed_pixels"], 0)
            self.assertEqual(items[5]["peak"], 40)
            self.assertEqual(items[5]["xy"], [2, 1])
            with Image.open(root / items[5]["diff"]) as diff:
                self.assertEqual(diff.getpixel((2, 1)), 255)
            (root / "walk" / "baseline-001.png").unlink()
            with self.assertRaises(ValueError):
                report(root)
