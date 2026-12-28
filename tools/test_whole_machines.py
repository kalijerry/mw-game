"""整件设备登记顺序、资源包读取和并行追加。"""

from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import pack_whole_machines as machines
from merge_registries import CONTENT_LIB, resolve


# 迁移前 2fcc83ecc 的主题顺序。新主题只在末尾追加，保持本段不动。
ORIGINAL = """
additive ceramic aircraft antimatter bio cement chip_sort textile_mill coke cold
crystal contract composite paper steam_water tape copperworks datacenter beam rf
display disposal era_device extraction instrument gate gather giant haul isotope
nanocarbon tether optics server orbit_station orbital park orbital_works launch_stack
photovoltaic press_line process railway rare_earth refractory rig_stage robot
reactor_material secondary rocket steelworks dense_works quantum superheavy timber
seawater waterworks welding gridworks switchyard gridline driveline board
""".split()


def listing(*topics):
    return "whole_machine_topics! {\n" + "".join(f"    {name}_items,\n" for name in topics) + "}\n"


def pack_keys(text, **tables):
    with TemporaryDirectory() as folder, patch.object(machines, "SOURCE", Path(folder)):
        (Path(folder) / "lib.rs").write_text(text, encoding="utf-8")
        for topic, key in tables.items():
            entry = f'const MACHINES: [Entry; 1] = [("{key}", "示例", &[])];\n'
            (Path(folder) / f"{topic}_items.rs").write_text(entry, encoding="utf-8")
        return machines.whole_machines()


class WholeMachineTopicsTest(unittest.TestCase):
    def test_history_is_a_prefix_and_real_tables_load(self):
        text = (machines.SOURCE / "lib.rs").read_text(encoding="utf-8")
        expected = [f"{name}_items" for name in ORIGINAL]
        self.assertEqual(machines.topic_names(text)[:len(expected)], expected)
        self.assertIn("plant_terminal_additive", machines.whole_machines())

    def test_parallel_additions_keep_main_first_and_once_each(self):
        base = listing("old")
        merged = resolve(CONTENT_LIB, base, listing("old", "alpha"), listing("old", "zinc"))
        keys = pack_keys(merged[CONTENT_LIB], old="first", alpha="drill", zinc="mill")
        self.assertEqual(keys, ["first", "mill", "drill"])

    def test_duplicate_topic_and_duplicate_machine_are_errors(self):
        with self.assertRaisesRegex(ValueError, "ore_items"):
            machines.topic_names(listing("ore", "ore"))
        with self.assertRaisesRegex(ValueError, "press"):
            pack_keys(listing("alpha", "beta"), alpha="press", beta="press")

    def test_reordering_the_original_topics_requires_review(self):
        base = listing("one", "two")
        self.assertIsNone(resolve(CONTENT_LIB, base, listing("two", "one"), base))

    def test_missing_or_malformed_topic_list_is_an_error(self):
        for text in ("", "whole_machine_topics! {}", listing("one").replace("_items,", ",")):
            with self.assertRaises(ValueError):
                machines.topic_names(text)
