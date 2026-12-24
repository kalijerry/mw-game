"""手绘贴图：脚本画不出来，提交在默认包里的 PNG（含 `_m.png`）本身就是原稿。

生成器照抄这些文件，重新生成默认包不会把它们盖掉。要改画面就直接改 PNG；
要让某张贴图改回脚本绘制，把它从这里删掉。方块贴图目前是 #1226 的 18 台机器、
#1540 的多方块部件和 #1539/#2111 的洁净室（均为 Pycnocline），`pack_handdrawn_blocks*.txt` 里列出的整块方块，物品图标是铭刻附魔的六张（#2822），
以及 `pack_handdrawn_items*.txt` 里一行一个列出的那些（#3224 起），它们最后写出，不改掉落替身，也不进改画的材质包。"""
from functools import lru_cache
from pathlib import Path

from PIL import Image

from pack_extra import tube_tiles
from pack_machines import machine_tiles
from pack_machines_heavy import heavy_machine_tiles
from pack_plant_parts import plant_part_tiles
from pack_plant_plate import plate_tiles

TILES = Path(__file__).resolve().parent.parent / "assets/packs/default/textures/block"
ICONS = ("archive_shelf", "blank_scroll", "disenchant_basin", "fusion_forge", "inscribed_scroll", "inscription_table")
MACHINES = ("assembler", "battery", "cooler_t2", "cooling_rack", "crusher", "electrolyzer_t1", "former_t1",
            "fractionator_t2", "fractionator_t3", "generator", "lathe_t1", "press", "smelting_furnace_t1",
            "still_t1", "warehouse", "water_pump_t1", "wire_drawer_t1")
FACES = ("front", "side", "top")
# 每批外来图标各放一个 `pack_handdrawn_items*.txt`，批与批之间不会撞文件。
ITEMS = tuple(name for path in sorted(Path(__file__).parent.glob("pack_handdrawn_items*.txt"))
              for name in path.read_text("utf-8").split())
PARTS = ("casing", "port_energy", "port_fluid_in", "port_fluid_out", "port_item",
         *(role + state for role in ("controller", "coil", "core", "lattice", "screen") for state in ("", "_ready", "_lit")),
         *("unit_" + unit for unit in ("turbine_hp_casing", "turbine_lp_casing", "turbine_generator", "turbine_exciter",
                                       "pool_rod_drive", "pool_refueler", "basin_cooling_pump", "basin_hoist", "cask_crane")))
# 整块方块的外来原稿，每批一个 `pack_handdrawn_blocks*.txt`。
BLOCKS = tuple(name for path in sorted(Path(__file__).parent.glob("pack_handdrawn_blocks*.txt"))
               for name in path.read_text("utf-8").split())
# 没有脚本版的原稿：方块还没登记，任何尺寸和材质包都从这 16 像素的图放大。
NEW = frozenset({"air_shower_active", "air_shower_closed", "air_shower_open", "cleanroom_breach_highlight",
                 "cleanroom_ceiling", "cleanroom_esd_floor", "cleanroom_wall", "exhaust_vent",
                 "pressure_ind_ok", "pressure_ind_warn", "yellowroom_ceiling", "yellowroom_esd_floor",
                 "yellowroom_filter_active", "yellowroom_uv_window", "yellowroom_wall",
                 *(f"filter_t{tier}{state}" for tier in (1, 2, 3) for state in ("", "_active"))})
NAMES = frozenset({f"{m}_{face}" for m in MACHINES for face in FACES}
                  | {f"plant_{part}_{face}" for part in PARTS for face in FACES}
                  | {"plant_window", "plant_plate", "plant_plate_brick", "solar_panel_t1_side", "solar_panel_t1_top", *BLOCKS}) | NEW


def load(name):
    """第 `name` 张原稿。"""
    with Image.open(TILES / (name + ".png")) as img:
        return img.convert("RGBA")


def item_originals():
    """`ITEMS` 里的物品图标原稿，16 像素。"""
    out = {}
    for name in ITEMS:
        with Image.open(TILES.parent / "item" / (name + ".png")) as img:
            out[name] = img.convert("RGBA")
    return out


def icons():
    """物品图标的原稿，16 像素。"""
    out = {}
    for name in ICONS:
        with Image.open(TILES.parent / "item" / (name + ".png")) as img:
            out[name] = img.convert("RGBA")
    return out


def surface(name):
    """同一张原稿的材质图。"""
    return load(name + "_m")


@lru_cache(None)
def _scripted():
    return {**machine_tiles(16), **heavy_machine_tiles(16), **tube_tiles(16), **plant_part_tiles(16), **plate_tiles(16),
            **{name: load(name) for name in NEW}}


def scripted(name):
    """脚本版的同名贴图：改画的材质包仍照它定材质。"""
    return _scripted()[name].convert("RGBA")
