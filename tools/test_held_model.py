"""手持器具：导出成工程文件再读回来要和原来一样；`art/items/` 和游戏数据要对得上。只用标准库。"""
import json
import unittest

from held_model import ART, MODELS, names, read, text
from held_model_convert import export, load
from rig_model_import import ModelError


def placed(model):
    """不看书写次序：每个部件连同装着它的各层组。"""
    def chain(item):
        out, at = [], item.get("bone")
        while at is not None:
            bone = model["bones"][at]
            out.append((bone["pivot"], bone.get("turn"), bone.get("draw")))
            at = bone.get("parent")
        return out

    return {key: sorted(json.dumps([{**i, "bone": None}, chain(i)], sort_keys=True) for i in model[key])
            for key in ("boxes", "points")}


class HeldModel(unittest.TestCase):
    def test_every_model_survives_a_round_trip(self):
        self.assertIn("bow", names())
        for name in names():
            model = read(MODELS / f"{name}.json")
            back = load(export(name, model))
            self.assertEqual(placed(back), placed(model), name)
            # 次序也要一样：没改过的文件导出再 apply，数据文件不能有改动。
            self.assertEqual(back, model, name)

    def test_committed_data_is_written_the_way_apply_writes_it(self):
        for name in names():
            path = MODELS / f"{name}.json"
            self.assertEqual(text(read(path)), path.read_text("utf-8"), name)

    def test_art_files_are_applied(self):
        for path in ART.glob("*.bbmodel"):
            self.assertEqual(load(read(path)), read(MODELS / f"{path.stem}.json"),
                             f"{path.name} 改过但没跑 held_model.py apply")

    def test_an_edit_in_the_editor_reaches_the_data(self):
        project = export("sword", read(MODELS / "sword.json"))
        blade = max((e for e in project["elements"]), key=lambda e: e["to"][1] - e["from"][1])
        blade["to"][1] += 3
        tallest = max(b["size"][1] for b in load(project)["boxes"])
        self.assertAlmostEqual(tallest, blade["to"][1] - blade["from"][1], places=4)

    def test_a_pivot_away_from_the_centre_moves_the_box(self):
        project = export("arrow", read(MODELS / "arrow.json"))
        cube = project["elements"][0]
        cube.update({"from": [0, 1, 0], "to": [2, 3, 2], "origin": [0, 0, 0], "rotation": [90, 0, 0]})
        self.assertEqual(load(project)["boxes"][0]["at"], [1, -1, 2])

    def test_unknown_material_is_refused(self):
        project = export("axe", read(MODELS / "axe.json"))
        project["textures"][0]["name"] = "rig_iron.png"
        with self.assertRaises(ModelError):
            load(project)


if __name__ == "__main__":
    unittest.main()
