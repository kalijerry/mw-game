"""独立校验脚本 tools/worldgen_v2_oracle.py 的单元测试。"""

import tempfile
import unittest
from pathlib import Path

import worldgen_v2_oracle as oracle


class WorldgenV2OracleTests(unittest.TestCase):
    def test_repo_salts_unique_and_in_range(self):
        by_val, errors = oracle.scan_salts()
        self.assertEqual(errors, [])
        self.assertGreaterEqual(len(by_val), 80)

    def test_salt_scanner_catches_collision_and_out_of_range(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "bad.rs"
            p.write_text(
                "pub const SALT_A: u32 = 0xD00;\n"
                "pub const SALT_B: u32 = 0xD00;\n"
                "pub const SALT_C: u32 = 0x100;\n",
                encoding="utf-8",
            )
            _, errors = oracle.scan_salts(Path(tmp))
            self.assertEqual(len(errors), 2)

    def test_hash_version_isolation_and_known_mix(self):
        self.assertEqual(oracle.mix64(0), 0xE220A8397B1DCDAF)
        self.assertEqual(oracle.mix64(0x9E37_79B9_7F4A_7C15), 0x6E789E6AA1B965F4)
        self.assertNotEqual(
            oracle.hash3_versioned(1, 42, 0xE10, 0, 0, 0),
            oracle.hash3_versioned(2, 42, 0xE10, 0, 0, 0),
        )
        self.assertEqual(
            oracle.hash2_versioned(2, 7, 0xE11, -3, 5),
            oracle.hash3_versioned(2, 7, 0xE11, -3, 0, 5),
        )

    def test_mst_symmetry_and_order_independence(self):
        regions = [(rx, rz) for rz in (-1, 0, 1) for rx in (-1, 0, 1)]
        for seed in oracle.SEEDS:
            nodes = oracle.region_nodes(seed, 0, 0)
            self.assertTrue(2 <= len(nodes) <= 4)
            mst = oracle.region_mst_edges(seed, 0, 0)
            self.assertEqual(len(mst), len(nodes) - 1)
            fwd = oracle.collect_edges(seed, regions)
            rev = oracle.collect_edges(seed, list(reversed(regions)))
            self.assertEqual(fwd, rev)
            self.assertEqual(oracle.edges_digest(fwd), oracle.edges_digest(rev))
            self.assertEqual(
                oracle.bridge_edge(seed, (0, 0), (1, 0)),
                oracle.bridge_edge(seed, (1, 0), (0, 0)),
            )

    def test_tie_breaking_uses_canonical_node_id(self):
        a = {"id": (0, 0, 0), "x": 0, "y": 10, "z": 0}
        b = {"id": (0, 0, 1), "x": 10, "y": 10, "z": 0}
        c = {"id": (0, 0, 2), "x": 0, "y": 10, "z": 10}
        self.assertEqual(oracle.edge_dist_sq(a, b), oracle.edge_dist_sq(a, c))
        self.assertLess(oracle.edge_key(a, b), oracle.edge_key(a, c))
        self.assertEqual(oracle.edge_key(a, b), oracle.edge_key(b, a))

    def test_verify_all_passes(self):
        report = oracle.verify_all()
        self.assertEqual(report["errors"], [])
        self.assertTrue(report["version_isolated"])
        self.assertEqual(set(report["seeds"]), {"42", "2026"})


if __name__ == "__main__":
    unittest.main()
