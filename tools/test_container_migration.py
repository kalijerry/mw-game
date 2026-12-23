"""核对容器旧档迁移包 mw-container-migration 的登记与单向依赖边界。"""

from pathlib import Path
import unittest

import check_structure as checks


class ContainerMigrationRulesTest(unittest.TestCase):
    root = Path.cwd().resolve()

    def test_dependencies_and_no_reverse_edge_to_play(self):
        expected = {"mw-items", "mw-migrate", "mw-runtime", "mw-sandbox", "mw-save", "mw-world"}
        self.assertEqual(checks.PACKAGES["mw-container-migration"][0], "client/container-migration")
        self.assertEqual(checks.PACKAGES["mw-container-migration"][1], expected)
        self.assertIn("mw-container-migration", checks.CLIENT_RUNTIME)
        self.assertIn("mw-container-migration", checks.PACKAGES["mw-play"][1])
        for forbidden, rel in (("mw-play", "client/play"), ("mw-graphics", "client/graphics")):
            edge = {"name": forbidden, "kind": None, "path": self.root / rel}
            self.assertTrue(checks.dependency_error("mw-container-migration", edge, self.root))
        for allowed in expected:
            edge = {"name": allowed, "kind": None, "path": self.root / checks.PACKAGES[allowed][0]}
            self.assertIsNone(checks.dependency_error("mw-container-migration", edge, self.root))


if __name__ == "__main__":
    unittest.main()
