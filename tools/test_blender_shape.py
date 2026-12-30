"""Blender 插件的换算部分：不需要 Blender。"""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "blender"))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from mw_bbmodel.parts import cross, dot, faces_of, mean, same, sub
from mw_bbmodel.rebuild import element_of
from mw_bbmodel.space import model_angles, scene_angles, to_model, to_scene
from rig_model_import import solid
from rig_model_prism import mesh


def cube(lo, hi, turn=(0, 0, 0), origin=(8, 8, 8)):
    faces = {f: {"uv": [1, 2, 9, 12], "texture": 0} for f in ("north", "south", "east", "west", "up", "down")}
    return {"uuid": "u", "type": "cube", "from": list(lo), "to": list(hi), "rotation": list(turn),
            "origin": list(origin), "faces": faces}


class Shape(unittest.TestCase):
    def rebuilt(self, element, old=None):
        out, note = element_of(faces_of(element), old, "box", "u")
        self.assertIsNone(note)
        self.assertTrue(same(faces_of(element), faces_of(out)), out)
        return out

    def test_axes_round_trip(self):
        point, angles = (3, 5, 7), (10, 20, 30)
        self.assertEqual(to_model(to_scene(point)), point)
        for a, b in zip(model_angles(scene_angles(angles)), angles):
            self.assertAlmostEqual(a, b)

    def test_faces_point_outwards(self):
        for face in faces_of(cube((0, 0, 0), (4, 4, 4))):
            a, b, c = face["points"][:3]
            normal = cross(sub(b, a), sub(c, a))
            self.assertGreater(dot(normal, sub(mean(face["points"]), (2, 2, 2))), 0)

    def test_boxes_stay_boxes(self):
        for turn in ((0, 0, 0), (0, 0, -21.5), (45, 0, 0), (0, 90, 0), (10, 20, 30)):
            old = cube((1, 2, 3), (5, 9, 4), turn)
            out = self.rebuilt(old, old)
            self.assertEqual((out["type"], out["from"], out["to"]), ("cube", [1, 2, 3], [5, 9, 4]))
            self.assertEqual(out["rotation"], list(turn))
            self.assertEqual(self.rebuilt(old)["type"], "cube")

    def test_long_thin_tilted_bar(self):
        old = cube((53.3, 75.98, 89.3), (54.7, 304.02, 90.7), (0, 0, -21.6148), (54, 190, 90))
        self.assertEqual(self.rebuilt(old, old)["type"], "cube")

    def test_flat_plane_stays_one_cube(self):
        old = cube((1, 0, 8), (15, 16, 8), (0, 45, 0))
        out = self.rebuilt(old, old)
        self.assertEqual((out["type"], out["from"], out["to"]), ("cube", [1, 0, 8], [15, 16, 8]))
        self.assertEqual(sorted(out["faces"]), sorted(old["faces"]))

    def test_tilted_cylinder_off_axis_goes_in_game(self):
        drum = {"axis": "y", "at": [8, 0, 8], "radius": 4, "span": [0, 16], "sides": 8, "phase": 22.5}
        points, faces = mesh(drum, 0, 0, (8, 8, 8))
        element = {"uuid": "u", "type": "mesh", "origin": [8, 8, 8], "rotation": [0, 0, 30],
                   "vertices": points, "faces": faces}
        out = solid(element, ["rig_steel"])
        self.assertEqual((out["drum"]["axis"], out["turn"]["axis"], out["turn"]["deg"]), ("y", "z", 30))
        self.assertAlmostEqual(out["drum"]["phase"] % 45, 22.5, places=2)

    def test_dragged_corner_is_a_mesh_not_lost(self):
        faces = faces_of(cube((0, 0, 0), (4, 4, 4)))
        for face in faces:
            face["points"] = [(9, 9, 9) if tuple(p) == (4, 4, 4) else p for p in face["points"]]
        out, _ = element_of(faces, None, "box", "u")
        self.assertEqual((out["type"], len(out["vertices"]), len(out["faces"])), ("mesh", 8, 6))
        self.assertTrue(same(faces, faces_of(out)))


class Package(unittest.TestCase):
    def test_bundled_rules_import_on_their_own(self):
        """装好的插件身边没有仓库：打进包里的检查代码要能单独导入。"""
        import subprocess
        import tempfile
        import zipfile

        from blender_addon import build

        with tempfile.TemporaryDirectory() as folder:
            zipfile.ZipFile(build(folder)).extractall(folder)
            code = "import sys; sys.path.insert(0, sys.argv[1]); import rig_model_import"
            game = str(Path(folder) / "mw_bbmodel" / "game")
            subprocess.run([sys.executable, "-I", "-B", "-c", code, game], check=True, cwd=folder)


if __name__ == "__main__":
    unittest.main()
