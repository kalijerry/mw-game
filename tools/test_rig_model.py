"""每台现有造型导出成工程文件再读回来，画出来和动起来都要和原来一样。只用标准库。"""
import json
import math
import tempfile
import unittest
from pathlib import Path

import rig_art
from gen_bodies_extent import swung
from pack_rig_topics import topics
from rig_model_export import FACES, embed, of_face
from rig_model_import import ModelError, rig_groups

TIMES = [0, .0005, .21, .5, .77, 1, 1.33, 1.999, 2.5, 3.1, 4.75, 6, 7.9, 11.43]


def value(curve, seconds):
    t = (seconds + curve.get("phase", 0)) % max(curve["period"], 1e-3)
    keys = curve["keys"]
    n = sum(k[0] <= t for k in keys)
    a = keys[max(n - 1, 0)]
    if n >= len(keys) or keys[n][0] <= a[0]:
        return a[1]
    b = keys[n]
    f = min(max((t - a[0]) / (b[0] - a[0]), 0), 1)
    if curve.get("ease"):
        f = f * f * (3 - 2 * f)
    return a[1] + (b[1] - a[1]) * f


def moved(point, op, seconds):
    """`client/src/voxel/rig/motion.rs` 的同一套算法。"""
    (kind, body), = op.items()
    if kind == "slide":
        v = value(body["curve"], seconds)
        return [p + d * v for p, d in zip(point, body["dir"])]
    if kind == "swell":
        v = value(body["curve"], seconds)
        return [c + (p - c) * v for p, c in zip(point, body["pivot"])]
    if kind == "spin":
        deg = (seconds / body["period"]) % 1 * 360 + body.get("phase", 0)
    else:
        deg = value(body["curve"], seconds)
    return swung({"axis": body["axis"], "deg": deg, "pivot": body["pivot"]}, point)


def pose(ops):
    out = []
    for seconds in TIMES:
        for point in ([0, 0, 0], [16, 0, 0], [0, 16, 0], [0, 0, 16]):
            for op in ops:
                point = moved(point, op, seconds)
            out += point
    return out


def shape(solid):
    """部件画出来的样子：几何、每面贴图、标记。"""
    tex = solid["tex"]
    turn = solid.get("turn")
    turn = turn if turn and turn["deg"] % 360 else None
    if "box" in solid:
        look = [of_face(tex, f) for f in FACES]
        where = solid["box"]
    else:
        d = solid["drum"]
        a, others = "xyz".index(d["axis"]), [k for k in range(3) if k != "xyz".index(d["axis"])]
        look = [tex.get("all"), tex.get("cap", tex.get("all")), d.get("phase", 0) % (360 / d["sides"])]
        wide = dict(zip(((a + 1) % 3, (a + 2) % 3), d.get("stretch", (1, 1))))
        where = [a, d["sides"], *(d["radius"] * wide[k] for k in others), d.get("hollow", 0), *d["span"], *(d["at"][k] for k in others)]
    spun = [turn["axis"], turn["deg"], *turn["pivot"]] if turn else []
    return [look, bool(solid.get("glow")), solid.get("use")], [*where], spun


def same(a, b):
    return len(a) == len(b) and all(math.isclose(x, y, abs_tol=.02) if isinstance(x, (int, float)) and isinstance(y, (int, float)) else x == y
                                    for x, y in zip(a, b))


def back(name, rig):
    return rig_groups(json.loads(json.dumps(embed(name, rig, {}))))


class RigModelTest(unittest.TestCase):
    def test_every_rig_survives_the_round_trip(self):
        for topic, module in topics().items():
            for name, make in module.RIGS.items():
                rig = make()
                groups = [g for g in rig["groups"] if g["solids"]]
                got = back(name, rig)
                with self.subTest(topic=topic, rig=name):
                    self.assertEqual(len(got), len(groups))
                    for old, new in zip(groups, got):
                        self.assertEqual(sorted(old.get("when", [])), sorted(new.get("when", [])))
                        self.assertEqual(bool(old.get("always")), bool(new.get("always")))
                        self.assertEqual(bool(old.get("ops")), bool(new.get("ops")), "会动的部件读回成了静止的")
                        self.assertTrue(same(pose(old.get("ops", [])), pose(new.get("ops", []))), "动作变了")
                        for a, b in zip(old["solids"], new["solids"], strict=True):
                            for x, y in zip(shape(a), shape(b)):
                                self.assertTrue(same(x, y), f"{a} → {b}")

    def test_named_folders_nest_and_hidden_faces_keep_their_look(self):
        def part(x, **extra):
            return {"box": [x, 0, 0, x + 4, 4, 4], "tex": {"all": "rig_stone"}, **extra}

        rig = {"size": [1, 1, 1], "groups": [{"name": "船壳/左舷", "solids": [part(0, hide=["up", "north"])]},
                                             {"name": "船壳/右舷", "solids": [part(4)]}, {"name": "甲板", "solids": [part(8)]}]}
        model = embed("x", rig, {})
        self.assertEqual([g["name"] for g in model["groups"]], ["船壳", "左舷", "右舷", "甲板"])
        self.assertEqual(len(model["outliner"]), 2)
        self.assertIsNone(model["elements"][0]["faces"]["up"]["texture"])
        got = rig_groups(model)
        self.assertEqual([g["solids"][0]["box"][0] for g in got], [0, 4, 8])
        self.assertEqual(got[0]["solids"][0]["tex"], {"all": "rig_stone"})

    def test_an_art_file_replaces_the_rig_of_its_name(self):
        rig = {"size": [1, 1, 1], "groups": [{"solids": [{"box": [0, 0, 0, 16, 4, 16], "tex": {"all": "rig_stone"}}]}]}
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "toy.bbmodel"
            path.write_text(json.dumps(embed("toy", rig, {})), "utf-8")
            modules = rig_art.apply({"t": type("T", (), {"RIGS": {"toy": lambda: {**rig, "size": [2, 1, 1], "groups": []}}})}, Path(folder))
            self.assertEqual(modules["t"].RIGS["toy"]()["size"], [2, 1, 1])
            self.assertEqual(modules["t"].RIGS["toy"]()["groups"], rig["groups"])
            with self.assertRaises(ModelError):  # 新造型要说清归哪个方块
                rig_art.apply({}, Path(folder))
            path.with_suffix(".json").write_text('{"blocks":["toy_block"]}', "utf-8")
            self.assertEqual(rig_art.apply({}, Path(folder))["art"].BLOCKS, {"toy_block": "toy"})

    def test_a_stretched_cylinder_stays_a_drum(self):
        """编辑器里整根拉宽的圆柱：读回来是同一个椭圆，不管几条边、顶点从哪起排。"""
        for sides in (4, 5, 8, 12, 16):
            for phase in (0, 180 / sides):
                drum = {"axis": "y", "at": [8, 0, 8], "radius": 6, "hollow": 0, "span": [0, 4], "sides": sides, "stretch": [1.7, 1], "phase": phase}
                rig = {"size": [1, 1, 1], "groups": [{"solids": [{"drum": drum, "tex": {"all": "rig_stone"}}]}]}
                (got,), = [g["solids"] for g in back("toy", rig)]
                model = embed("toy", {**rig, "groups": [{"solids": [got]}]}, {})
                with self.subTest(sides=sides, phase=phase):
                    old = embed("toy", rig, {})["elements"][0]
                    a, b = ([[o + c for o, c in zip(e["origin"], v)] for v in e["vertices"].values()] for e in (old, model["elements"][0]))
                    for point in a:
                        turn = model["elements"][0]["rotation"]
                        there = b if not any(turn) else [swung({"axis": "y", "deg": turn[1], "pivot": model["elements"][0]["origin"]}, q) for q in b]
                        self.assertTrue(any(math.dist(point, q) < .05 for q in there), f"{point} 不见了")

    def test_mistakes_name_the_part(self):
        rig = {"size": [1, 1, 1], "groups": [{"solids": [{"box": [0, 0, 0, 16, 4, 16], "tex": {"all": "rig_stone"}}]}]}
        model = embed("toy", rig, {})
        model["elements"][0]["rotation"] = [10, 20, 0]
        with self.assertRaisesRegex(ModelError, "box"):
            rig_groups(model)


if __name__ == "__main__":
    unittest.main()
