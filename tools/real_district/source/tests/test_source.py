from io import BytesIO
from math import cos, radians, sin, sqrt
from pathlib import Path
from shutil import copy2
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch
import json

from tools.real_district.source import Region, digest, load
from tools.real_district.source.__main__ import approve, stage
from tools.real_district.source.fixtures.corner import snapshot


class SourceTests(TestCase):
    def setUp(self):
        directory = TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.path = Path(directory.name)

    def release(self, path, version):
        return {"version": version, "sha256": digest(path), "bytes": path.stat().st_size,
                "url": "http://127.0.0.1:0/unavailable"}

    def test_duplicate_tiles_and_optional_fields(self):
        version = snapshot(self.path / "corner.zip")
        data = load(version)
        self.assertEqual(len(data["buildings"]), 1)
        self.assertEqual(data["buildings"][0]["id"], "corner")
        self.assertIsNone(data["buildings"][0]["height"])
        self.assertEqual(data["buildings"][0]["floors"], 1)
        self.assertEqual(data["source"]["missing"], ["frn", "veg"])
        self.assertEqual(data["source"]["files"]["bldg"], 2)
        self.assertEqual(load(version, layers=("bldg",))["terrain"], [])

    def test_stage_approve_restore_and_offline_cache(self):
        first = snapshot(self.path / "one.zip")
        second = snapshot(self.path / "two.zip", 2)
        cache = self.path / "cache"
        releases = [self.release(first, "one"), self.release(second, "two")]
        v1 = stage(cache, releases[0], first)
        approve(cache, releases[0])
        with self.assertRaises(OSError):
            stage(cache, {**releases[1], "sha256": "a" * 64})
        self.assertEqual(stage(cache, releases[0]), v1)
        v2 = stage(cache, releases[1], second)
        self.assertEqual(json.loads((cache / "active.json").read_text())["archive"], v1.name)
        approve(cache, releases[1])
        self.assertEqual(json.loads((cache / "active.json").read_text())["archive"], v2.name)
        approve(cache, releases[0])
        restored = stage(self.path / "restored", releases[0], copy2(v1, self.path / "backup.zip"))
        self.assertEqual(load(v1), load(restored))
        self.assertEqual(load(v2)["buildings"][0]["floors"], 2)

    def test_stage_resumes_a_truncated_download(self):
        path = snapshot(self.path / "corner.zip")
        archive = path.read_bytes()
        release = self.release(path, "one")
        cache = self.path / "cache"
        cache.mkdir()
        part = cache / f"{release['sha256']}.part"
        split = len(archive) // 2
        part.write_bytes(archive[:split])

        class Response(BytesIO):
            status = 206
            headers = {"Content-Range": f"bytes {split}-{len(archive) - 1}/{len(archive)}"}

        with patch("tools.real_district.source.__main__.urlopen", return_value=Response(archive[split:])) as open_url:
            saved = stage(cache, release)
        self.assertEqual(open_url.call_args.args[0].get_header("Range"), f"bytes={split}-")
        self.assertEqual(saved.read_bytes(), archive)
        self.assertFalse(part.exists())

    def test_corrupt_sources_have_specific_errors(self):
        path = snapshot(self.path / "corner.zip")
        with self.assertRaisesRegex(ValueError, "SHA-256 mismatch"):
            load(path, sha256="0" * 64)
        path.write_bytes(path.read_bytes()[:500])
        with self.assertRaisesRegex(ValueError, "invalid or truncated"):
            load(path)
        snapshot(path, terrain=False)
        with self.assertRaisesRegex(ValueError, "dem"):
            load(path)
        snapshot(path, extra="../escape.gml")
        with self.assertRaisesRegex(ValueError, "unsafe archive entry"):
            load(path)

    def test_center_and_corners_against_cartesian_tangent_plane(self):
        region = Region()
        a, flattening = 6378137.0, 1 / 298.257222101
        b = a * (1 - flattening)

        def cartesian(lat, lon):
            lat, lon = radians(lat), radians(lon)
            radius = a * a / sqrt(a * a * cos(lat)**2 + b * b * sin(lat)**2)
            return (radius * cos(lat) * cos(lon), radius * cos(lat) * sin(lon),
                    radius * (b / a)**2 * sin(lat))

        lat, lon = radians(region.latitude), radians(region.longitude)
        axes = [(-sin(lon), cos(lon), 0), (sin(lat)*cos(lon), sin(lat)*sin(lon), -cos(lat))]
        origin = cartesian(region.latitude, region.longitude)
        points = [(0, 0)] + [(y, x) for y in (-0.00225, 0.00225) for x in (-0.00276, 0.00276)]
        for dy, dx in points:
            latitude, longitude = region.latitude + dy, region.longitude + dx
            delta = [v - o for v, o in zip(cartesian(latitude, longitude), origin)]
            reference = [sum(v * direction for v, direction in zip(delta, axis)) for axis in axes]
            rounded = [round(p) for p in region.project(latitude, longitude, 25)[:2]]
            self.assertLess(max(abs(p - q) for p, q in zip(reference, rounded)), 1)
