"""Blender 插件整条路：要 `bpy`（`pip install bpy`，或在 Blender 里跑），没有就跳过。"""
import base64
import io
import json
import math
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools" / "blender"))
sys.path.insert(0, str(ROOT / "tools"))

try:
    import bpy
except ImportError:
    bpy = None

SHIP = ROOT / "art" / "ships" / "naval_gun_small.bbmodel"


@unittest.skipUnless(bpy, "没有 bpy")
class Scene(unittest.TestCase):
    def setUp(self):
        from mw_bbmodel import reader, writer
        from rig_model_import import rig_groups

        self.reader, self.writer, self.game = reader, writer, rig_groups
        bpy.ops.wm.read_factory_settings(use_empty=True)
        self.folder = tempfile.TemporaryDirectory()
        self.out = Path(self.folder.name) / "machines" / "test.bbmodel"
        self.out.parent.mkdir()

    def tearDown(self):
        self.folder.cleanup()

    def saved(self):
        notes = self.writer.save(self.out)
        return json.loads(self.out.read_text("utf-8")), notes

    def steel(self):
        image = bpy.data.images.new("rig_steel", 16, 16)
        material = bpy.data.materials.new("rig_steel")
        material.use_nodes = True
        node = material.node_tree.nodes.new("ShaderNodeTexImage")
        node.image = image
        return material

    def add(self, kind, **options):
        getattr(bpy.ops.mesh, f"primitive_{kind}_add")(**options)
        bpy.context.object.data.materials.append(self.steel() if "rig_steel" not in bpy.data.materials else bpy.data.materials["rig_steel"])
        return bpy.context.object

    def solids(self, model):
        return [s for g in self.game(model) for s in g["solids"]]

    def test_untouched_file_is_identical(self):
        for merge in (False, True):
            bpy.ops.wm.read_factory_settings(use_empty=True)
            self.reader.load(SHIP, merge)
            model, notes = self.saved()
            self.assertEqual((model, notes), (json.loads(SHIP.read_text("utf-8")), []))

    def test_moving_one_part_changes_only_it(self):
        self.reader.load(SHIP, False)
        part = next(o for o in bpy.context.scene.objects if o.type == "MESH")
        part.location.z += 1  # 往上一格
        model, notes = self.saved()
        before = json.loads(SHIP.read_text("utf-8"))
        changed = [(a, b) for a, b in zip(before["elements"], model["elements"]) if a != b]
        self.assertEqual((len(changed), notes), (1, []))
        lifted = changed[0][1]
        self.assertEqual(lifted["type"], changed[0][0].get("type", "cube"))

    def test_primitives_made_from_scratch(self):
        self.add("cube", size=1, location=(.5, .5, .5))
        self.add("cylinder", vertices=12, radius=.4, depth=1, location=(1.5, .5, .5))
        self.add("cylinder", vertices=8, radius=.25, depth=1, location=(.5, 1.5, .25), rotation=(0, math.pi / 2, 0))
        self.add("cylinder", vertices=8, radius=.25, depth=1, location=(1.5, 1.5, .8), rotation=(0, math.radians(30), 0))
        model, notes = self.saved()
        self.assertEqual(notes, [])
        solids = self.solids(model)
        self.assertEqual(sorted("box" if "box" in s else s["drum"]["axis"] for s in solids), ["box", "x", "y", "y"])
        box = next(s for s in solids if "box" in s)["box"]
        self.assertEqual(box, [0, 0, -16, 16, 16, 0])
        tilted = next(s for s in solids if "turn" in s and s["turn"]["axis"] != s["drum"]["axis"])
        self.assertEqual((tilted["turn"]["axis"], tilted["turn"]["deg"], tilted["drum"]["phase"] % 45), ("z", -30, 22.5))

    def test_joined_parts_and_modifiers_split_back(self):
        self.add("cube", size=1, location=(.5, -.5, .5))
        first = bpy.context.object
        self.add("cube", size=1, location=(2.5, -.5, .5))
        first.select_set(True)
        bpy.context.view_layer.objects.active = first
        bpy.ops.object.join()
        array = bpy.context.object.modifiers.new("array", "ARRAY")
        array.count, array.use_relative_offset, array.use_constant_offset = 2, False, True
        array.constant_offset_displace = (0, 0, 2)
        model, notes = self.saved()
        self.assertEqual((len(self.solids(model)), notes), (4, []))

    def test_group_rotation_is_baked_and_animation_reaches_game(self):
        bpy.ops.object.empty_add(location=(1, -1, 0))
        hub = bpy.context.object
        hub.rotation_mode = "XZY"
        cube = self.add("cube", size=1, location=(2, -1, .5))
        cube.parent, cube.matrix_parent_inverse = hub, hub.matrix_basis.inverted()
        hub.keyframe_insert("rotation_euler", frame=0)
        bpy.context.scene.render.fps = 100
        hub.rotation_euler.z = math.tau
        hub.keyframe_insert("rotation_euler", frame=200)
        from mw_bbmodel.motion import curves

        for curve in curves(hub):
            for point in curve.keyframe_points:
                point.interpolation = "LINEAR"
        bpy.context.scene.frame_set(0)
        model, notes = self.saved()
        self.assertEqual(notes, [])
        group = next(g for g in self.game(model) if g.get("ops"))
        self.assertEqual(group["ops"][0]["spin"]["period"], 2)
        self.assertEqual(group["ops"][0]["spin"]["pivot"], [16, 0, 16])

    def test_unreadable_shape_is_kept_and_reported(self):
        self.add("ico_sphere", radius=.5, location=(.5, -.5, .5))
        model, notes = self.saved()
        self.assertEqual(model["elements"][0]["type"], "mesh")
        self.assertEqual(len(model["elements"][0]["faces"]), 80)
        self.assertIn("进不了游戏", notes[0])

    def test_blender_export_opens_again(self):
        self.add("cube", size=1, location=(.5, -.5, .5))
        model, _ = self.saved()
        bpy.ops.wm.read_factory_settings(use_empty=True)
        self.reader.load(self.out)
        again, _ = self.saved()
        self.assertEqual(again, model)


if __name__ == "__main__":
    unittest.main()
