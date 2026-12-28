"""Write the ironclad look samples: `gen_naval_samples.py <directory>`.

The directory gets a texture layer (`MW_PACK=<directory>`), the sample rigs and one capture scene per set of
pictures (`MW_RIGS=<directory>/<name>.json`). Nothing here reaches the default pack."""
import json
import math
import sys
from pathlib import Path

from gen_rigs import dump
from pack_naval_tiles import tiles as naval_tiles
from pack_rig_tiles import tiles
from pack_rig_topics import topics
from pack_rigs_naval_ship import layout

MANIFEST = {"format_version": 1, "id": "naval_samples", "name": "Naval look samples", "version": "1.0.0", "tile_size": 16,
            "authors": ["mw-game contributors"], "license": "Project asset, produced by tools/gen_naval_samples.py"}


def at(rig, x, y, z, turns=0, light=(0, 15)):
    return {"rig": rig, "at": [x, y, z], "turns": turns, "light": list(light), "look": "run", "offset": 3.3}


def ship(hurt):
    """The whole ship, its keel 3 blocks under the water and its centre line 9 south of the scene's corner."""
    return [at(name, x, y - 3, z, turns) for name, x, y, z, turns in layout(hurt)]


def shot(name, eye, target, fov=50):
    return {"name": name, "eye": eye, "target": target, "fov": math.radians(fov), "from": 4.0}


def scene(machines, shots, hours=10.2, size=(1920, 1080), fills=()):
    return {"rigs": "rigs.json", "size": list(size), "hours": hours, "fills": list(fills), "machines": machines, "shots": shots}


def scenes():
    whole = [shot("ship-whole", [156, 36, 104], [66, 3, 8], 44), shot("ship-side", [58, 10, 108], [58, 8, 9], 42),
             shot("ship-bow", [132, 9, 34], [88, 7, 8], 48), shot("ship-mid", [78, 20, 44], [52, 8, 8], 55)]
    turret = [shot("turret-front", [104, 14, 25], [83, 9, 9], 45), shot("turret-deck", [95, 17, 20], [80, 8, 9], 55)]
    hit = [shot("hit-whole", [156, 36, 104], [66, 3, 8], 44), shot("hit-breach", [72, 9, 40], [60, 3, 15], 48),
           shot("hit-turret", [104, 14, 25], [83, 9, 9], 45)]
    # plates and parts are shot from the south, so they are turned round to face it
    wall, y = [], 2
    for n, (kind, way) in enumerate((("riv", "h"), ("riv", "v"), ("weld", "h"), ("weld", "v"))):
        wall += [at(f"naval_wall_{kind}_{way}", 8 * n, y + 5, -2, 2), at(f"naval_wall_{kind}_{way}_hit", 8 * n, y, 0, 2)]
    deck = [["planks", [-8, 1, -8], [38, 1, 6]]]
    parts = [at("naval_secondary", 0, 2, 2, 2), at("naval_secondary_hit", 6, 2, 2, 2), at("naval_funnel", 12, 2, -1, 2), at("naval_conning", 23, 2, -4, 2),
             at("naval_windlass", 36, 2, -2, 2), at("naval_anchor", 44, 2, 0, 2)]
    return {"ship": scene(ship(False), whole + turret), "ship-hit": scene(ship(True), hit),
            "plates": scene(wall, [shot("plates", [15, 9, 40], [15, 7, 0], 40)], hours=13.5, fills=deck),
            "plates-near": scene(wall, [shot("plates-near-riveted", [6, 9, 17], [8, 7, 0], 48), shot("plates-near-welded", [22, 9, 17], [24, 7, 0], 48)], hours=13.5, fills=deck),
            "parts": scene(parts, [shot("parts", [23, 17, 46], [23, 9, 0], 52)], hours=13.5, fills=[["planks", [-8, 1, -12], [56, 1, 14]]])}


def write(out):
    textures = out / "textures/block"
    textures.mkdir(parents=True, exist_ok=True)
    (out / "pack.json").write_text(json.dumps(MANIFEST, indent=2) + "\n", encoding="utf-8")
    makers = {name: make for topic, pack in topics().items() if topic.startswith("naval") for name, make in pack.RIGS.items()}
    (out / "rigs.json").write_text(dump({name: make() for name, make in makers.items()}), encoding="utf-8")
    for name, image in {**tiles(), **naval_tiles()}.items():
        image.save(textures / f"{name}.png")
    for name, data in scenes().items():
        (out / f"{name}.json").write_text(json.dumps(data), encoding="utf-8")


if __name__ == "__main__":
    write(Path(sys.argv[1]))
