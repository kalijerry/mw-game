"""用桌面客户端拍摄铁甲舰工程稿。受损取自静态模型，未模拟炮击和进水。

在仓库根目录运行 python3 -B tools/gen_naval_samples.py target/naval。
设置环境变量 MW_PACK=target/naval 和 MW_RIGS=target/naval/ship.json，再运行
mw-game --top --snapshot target/naval/frame.png。客户端按镜头名保存 PNG。

更换 MW_RIGS 的文件名可拍其他场景。
- ship.json 和 ship-hit.json 用同一组机位对照整舰与水线破口。
- guns.json 和 parts.json 展示主炮受损前后以及副炮、烟囱、指挥塔与锚机。
- plates.json 和 plates-near.json 对照铆接和焊接钢板的横竖铺法与损伤。
- panels.json 用独立的两格钢板拼成连续板带，上排完好，下排各换一块受损件。
"""
import json
import sys
from pathlib import Path

import rig_art
from gen_rigs import dump
from pack_rigs_naval_wall import PLATES

MANIFEST = {"format_version": 1, "id": "naval_samples", "name": "Naval look samples", "version": "1.0.0", "tile_size": 16,
            "authors": ["mw-game contributors"], "license": "Project asset, produced by tools/gen_naval_samples.py"}
SHIPS = rig_art.ART / "ships"


def at(rig, x, y, z, turns=0):
    return {"rig": rig, "at": [x, y, z], "turns": turns, "light": [0, 15], "look": "run"}


def shot(name, eye, target, fov):
    # 客户端的画面帧以度为单位，最小垂直视角为 30 度。
    return {"name": name, "eye": eye, "target": target, "fov": fov, "from": 4.0}


def scene(machines, shots, size=(1920, 1080), hours=10.2, fills=(), lift=0):
    return {"size": list(size), "hours": hours, "lift": lift, "fills": list(fills), "machines": machines, "shots": shots}


def ship(hurt):
    # 船首朝东，破口在南舷。两稿保持相同的光照、机位和水线。
    prefix = "hit" if hurt else "ship"
    model = "naval_ship_hit" if hurt else "naval_ship"
    # 原地面有树，水池架在树冠上方，最上层水的顶面接近相对高度零。
    water = [["stone", [-92, -4, -80], [92, -4, 66]], ["water", [-92, -3, -80], [92, -1, 66]]]
    return scene([at(model, -60, -3, -11)], [
        shot(prefix + "-whole", [3, 18, 41], [1, 11, 0], 70),
        shot(prefix + "-side", [0, 9, 40], [-1, 11, 0], 74),
        shot(prefix + "-bow", [58, 16, 29], [31, 8, 0], 56),
        shot(prefix + "-mid", [42, 15, 30], [10, 10.5, 1], 52),
        shot(prefix + "-turret", [45, 14, 16], [24, 9, 0], 39),
        shot(prefix + "-breach", [5, 4.5, 24], [0, 2.8, 9], 34),
    ], size=(2520, 1080), lift=20, fills=water)


def panels(deck):
    # 每组拼满 4×2 格。只替换其中一件，检验接缝、铺向和受损后的占位。
    plates = []
    for k, joint in enumerate(PLATES):
        w, h = (2, 1) if joint.endswith("_h") else (1, 2)
        for y in (1, 4):
            for row in range(0, 2, h):
                for col in range(0, 4, w):
                    hit = "_hit" if y == 1 and row == 0 and col == 2 else ""
                    plates.append(at(f"naval_plate_{joint}{hit}", -9 + 5 * k + col, y + row, 0, 2))
    back = deck + [["concrete", [-11, 0, -2], [11, 6, -1]]]
    return scene(plates, [
        shot("panels", [.5, 4.5, 14], [.5, 3.5, 0], 37),
        shot("panels-riv", [-2, 2.8, 7], [-4.5, 2, 0], 36),
        shot("panels-weld", [5.5, 2.8, 7], [5.5, 2, 0], 36),
    ], size=(2520, 1080), fills=back, lift=19)


def scenes():
    deck = [["planks", [-68, -1, -45], [68, -1, 27]]]
    wall = [at("naval_plates", -15, 0, -2, 2)]
    backdrop = deck + [["concrete", [-18, 0, -4], [17, 9, -3]]]
    plates = scene(wall, [
        shot("plates", [0, 5.6, 27], [0, 4.5, 0], 30),
        shot("rivets", [-8, 3, 9.8], [-8, 2, 1], 36),
        shot("welds", [8, 3, 9.8], [8, 2, 1], 36),
    ], size=(2520, 1080), fills=backdrop, lift=19)
    near = scene(wall, [
        shot("plates-near-riveted", [-8, 5.5, 15], [-8, 4.5, 0], 40),
        shot("plates-near-welded", [8, 5.5, 15], [8, 4.5, 0], 40),
    ], size=(1680, 1120), fills=backdrop, lift=19)
    parts = scene([at("naval_gun_small", -20, 0, -4, 2), at("naval_chimney", -11, 0, -4, 2),
                   at("naval_tower", 0, 0, -6, 2), at("naval_anchor_gear", 15, 0, -4, 2)], [
        shot("parts", [4, 15, 44], [4, 11.5, 0], 41),
        shot("gun-small", [-12, 4, 7], [-18.3, 1.5, 0.4], 33),
        shot("anchor", [26, 8, 11], [20.5, 0.2, 1.3], 44),
        shot("chimney", [-4, 8, 10], [-7, 4.2, 1], 49),
        shot("tower", [13, 11, 16], [6.5, 4.5, 2], 47),
    ], fills=deck, lift=19)
    guns = scene([at("naval_gun_main", -40, 0, -9, 2), at("naval_gun_main_hit", 28, 0, -9, 2)], [
        shot("gun-main", [-47, 9, 15], [-33.6, 3, 0.4], 36),
        shot("gun-main-hit", [21, 9, 15], [34.4, 3, 0.4], 36),
    ], hours=14.5, fills=deck, lift=19)
    return {"ship": ship(False), "ship-hit": ship(True), "plates": plates, "plates-near": near,
            "parts": parts, "guns": guns, "panels": panels(deck)}


def write(out):
    # 只拍交付的工程文件。缺稿或缺贴图时直接报错，避免悄悄退回脚本造型。
    textures = out / "textures/block"
    textures.mkdir(parents=True, exist_ok=True)
    (out / "pack.json").write_text(json.dumps(MANIFEST, indent=2) + "\n", encoding="utf-8")
    shots = scenes()
    names = {m["rig"] for data in shots.values() for m in data["machines"]}
    rigs = {name: rig_art.load(SHIPS / f"{name}.bbmodel") for name in sorted(names)}
    used = {t for r in rigs.values() for g in r["groups"] for s in g["solids"] for t in s["tex"].values()}
    embedded = rig_art.tiles(SHIPS)
    for tile in sorted(used):
        (textures / f"{tile}.png").write_bytes(embedded[tile])
    for name, data in shots.items():
        # 客户端会为整张造型表建网格。拍单件时不用加载两艘整舰。
        selected = {m["rig"]: rigs[m["rig"]] for m in data["machines"]}
        data["rigs"] = f"{name}-rigs.json"
        (out / data["rigs"]).write_text(dump(selected), encoding="utf-8")
        (out / f"{name}.json").write_text(json.dumps(data), encoding="utf-8")


if __name__ == "__main__":
    write(Path(sys.argv[1]))
