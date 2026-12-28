"""手画展开图：每个面按 UV 取到画的那一块。排版不用 Pillow，取像素那一项没有就跳过。"""
import base64
import importlib.util
import io
import unittest

import rig_skin
from rig_model_import import rig_groups

PIL = importlib.util.find_spec("PIL")


def model(rotation=0, box=(0, 0, 0, 8, 8, 8)):
    faces = {name: {"uv": [0, 0, 8, 8], "texture": 0, "rotation": rotation} for name in rig_skin.CORNERS}
    cube = {"uuid": "c", "type": "cube", "from": list(box[:3]), "to": list(box[3:]), "faces": faces}
    return {"meta": {"format_version": "5.0"}, "textures": [{"name": "paint.png"}], "elements": [cube], "outliner": ["c"]}


def laid(data, size=16):
    rig = {"groups": rig_groups(data), "sheets": {0: (size, size)}}
    places, pages = rig_skin.layout("t", rig)
    return rig["groups"][0]["solids"][0], places, pages


class RigSkinTest(unittest.TestCase):
    def test_faces_painted_from_one_region_share_one_patch(self):
        solid, places, pages = laid(model())
        self.assertEqual((len(places), pages, len(solid["skin"])), (1, 1, 6))
        self.assertEqual(solid["tex"], {"all": "rig_art_t_0"})

    def test_long_faces_are_cut_into_layer_sized_pieces(self):
        solid, _, _ = laid(model(box=(0, 0, 0, 40, 8, 8)))
        self.assertEqual(len(solid["skin"]), 4 * 3 + 2)
        self.assertTrue(all(0 <= n <= 128 for f in solid["skin"] for v in f["v"] for n in v[3:]))

    def test_many_pieces_share_one_whole_block(self):
        data = model(box=(0, 0, 0, 48, 48, 48))
        for face in data["elements"][0]["faces"].values():
            face["uv"] = [0, 0, 16, 16]
        solid, places, pages = laid(data)
        self.assertEqual(pages, 1)  # 六个面各 48 见方，54 块小层大小的图，只有不同的才占地方
        self.assertLessEqual(len(places), 16)

    def test_a_clear_name_keeps_the_ready_made_materials(self):
        data = model()
        data["textures"] = [{"name": "rig_stone.png"}]
        self.assertNotIn("faces", rig_groups(data)[0]["solids"][0])

    @unittest.skipUnless(PIL, "要 Pillow")
    def test_pixels_follow_the_uv_of_each_face(self):
        from PIL import Image

        sheet = Image.new("RGBA", (16, 16), (0, 0, 255, 255))
        sheet.putpixel((0, 0), (255, 0, 0, 255))
        buffer = io.BytesIO()
        sheet.save(buffer, "PNG")
        source = "data:image/png;base64," + base64.b64encode(buffer.getvalue()).decode()
        for rotation, east in ((0, 8), (90, 0)):  # 朝北的面：左上角在东，顺时针转 90 度后到西
            solid, places, pages = laid(model(rotation))
            tiles = rig_skin.paint("t", places, pages, {0: source})
            north = next(f["v"] for f in solid["skin"] if all(v[2] == 0 for v in f["v"]))
            x, y, _, u, v = next(p for p in north if (p[0], p[1]) == (east, 8))
            inside = (u // 2 - (u > min(q[3] for q in north)), v // 2 - (v > min(q[4] for q in north)))
            self.assertEqual(tiles["rig_art_t_0"].size, (64, 64))
            self.assertEqual(tiles["rig_art_t_0"].getpixel(inside), (255, 0, 0, 255), f"{rotation} {north}")


if __name__ == "__main__":
    unittest.main()
