"""Unit tests for `tools/vein_oracle.py`."""

import json
import tempfile
import unittest
from pathlib import Path

import vein_oracle


class VeinOracleTests(unittest.TestCase):
    def test_repo_passes_all_invariants(self):
        report = vein_oracle.build_report()
        self.assertTrue(report["ok"], report)
        self.assertGreaterEqual(report["salt_count"], 20)
        self.assertEqual(report["duplicate_salts"], [])
        self.assertEqual(report["out_of_range_salts"], [])
        self.assertEqual(report["banned_hits"], [])
        self.assertEqual(report["grade_block_variants"], [])
        self.assertEqual(report["seed_anomalies"], [])

    def test_detects_duplicate_and_out_of_range_salts(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            (d / "vein_a.rs").write_text("pub const SALT_A: u32 = 0xE71;\n", "utf-8")
            (d / "vein_b.rs").write_text(
                "pub const SALT_B: u32 = 0xE71;\npub const SALT_C: u32 = 0x301;\n", "utf-8"
            )
            _, dups, oor = vein_oracle.scan_salts(d)
            self.assertEqual(len(dups), 1)
            self.assertEqual(len(oor), 1)

    def test_detects_banned_float_and_grade_variants(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            (d / "vein_bad.rs").write_text("fn x() -> f32 { let _ = Instant::now(); 0.0 }\n", "utf-8")
            hits = vein_oracle.scan_banned_apis(d)
            self.assertEqual({h["kind"] for h in hits}, {"float_type", "instant_now"})
            bp = d / "blocks.json"
            bp.write_text(json.dumps({"blocks": {"base:ore_iron_rich": {}, "base:ore_iron": {}}}), "utf-8")
            self.assertEqual(vein_oracle.scan_grade_block_variants(bp), ["base:ore_iron_rich"])


if __name__ == "__main__":
    unittest.main()
