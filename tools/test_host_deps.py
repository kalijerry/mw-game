"""宿主依赖清单的写法：一行一个、按名排序，接线模块不用登记。"""

import tomllib
import unittest

import merge_registries as registries
from project_files import ROOT
import wiring_rules


class HostDepsTest(unittest.TestCase):
    def test_each_list_is_sorted_one_name_per_line(self):
        files = sorted(wiring_rules.HOST_DEPS.glob("*.txt"))
        self.assertTrue(files)
        for path in files:
            names = path.read_text(encoding="utf-8").splitlines()
            self.assertEqual(names, sorted(set(names)), f"{path.name} 要一行一个、按名排序、不重复")
            self.assertFalse([n for n in names if n.startswith("mw-mod-")], f"{path.name} 不用登记 mw-mod-*")
            self.assertIn(path.stem, wiring_rules.WIRING)

    def test_hosts_accept_every_wiring_module(self):
        for name in (p.stem for p in wiring_rules.HOST_DEPS.glob("*.txt")):
            self.assertLessEqual(set(wiring_rules.MODS), wiring_rules.WIRING[name][1], name)

    def test_pack_features_stay_one_per_line(self):
        data = tomllib.loads((ROOT / "crates/mw-packs/Cargo.toml").read_text(encoding="utf-8"))
        text = (ROOT / "crates/mw-packs/Cargo.toml").read_text(encoding="utf-8")
        for feature, items in data["features"].items():
            if len(items) >= 4:
                self.assertEqual(items, sorted(items), feature)
                self.assertIn(f"{feature} = [\n", text, feature)

    def test_old_style_additions_move_to_the_lists(self):
        base = 'WIRING = {\n    "mw-packs": ("crates/mw-packs", {\n        "mw-a", "mw-mod-x",\n    }),\n}\n'
        ours = base.replace('"mw-a",', '"mw-a", "mw-b",')
        theirs = registries.split_hosts(base)[0]
        solved = registries.resolve(registries.WIRING_RULES, base, ours, theirs)
        self.assertEqual(solved[registries.HOST_DIR + "mw-packs.txt"], ({"mw-b"}, set()))
        self.assertEqual(solved[registries.WIRING_RULES], theirs)

    def test_old_style_features_become_one_per_line(self):
        base = '[features]\nplant = ["a", "b", "c", "d"]\n\n[dependencies]\n'
        ours = base.replace('"d"]', '"d", "bb"]')
        theirs = registries.one_per_line(base.replace('"d"]', '"d", "e"]'))
        merged = registries.resolve(registries.PACKS_MANIFEST, base, ours, theirs)
        text = merged[registries.PACKS_MANIFEST]
        self.assertEqual(tomllib.loads(text)["features"]["plant"], ["a", "b", "bb", "c", "d", "e"])

    def test_name_lists_merge_both_sides(self):
        self.assertEqual(registries.merge_names("a\nc\n", "a\nb\nc\n", "c\nd\n"), "b\nc\nd\n")


if __name__ == "__main__":
    unittest.main()
