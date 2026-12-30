"""Writes the default resource pack at any tile size.

Many parts are drawn natively at the requested size. Above 16 px `pack_fine` redraws
the block tiles that are 16-native, and icons and skins get finer pixels from
`pack_fine_detail`; the font is enlarged by an integer factor. Output is deterministic.

Usage: python3 -B tools/gen_default_pack.py [DIR] [--size 16|32|64]
Without `--size` the pack is written at 16 px, together with the block and item textures of
the finer sizes the player can choose, in `sizes/32` and `sizes/64`. With it, one whole pack of that size.
"""
import json
import shutil
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import block_art
import texture_art
from pack_villager import villager_tiles
from pack_camera_blocks import camera_tiles
from pack_campfire import campfire_tiles
from pack_casting import casting_tiles
from pack_command_blocks import command_tiles
from pack_vehicle_blocks import vehicle_tiles
from pack_hull import hull_icons, hull_tiles
from pack_voyage import voyage_tiles
from pack_mainline import mainline_tiles
from pack_mainline_icons import mainline_icons
from pack_vehicle_kits import vehicle_kit_icons
from pack_expedition_blocks import expedition_tiles
from pack_rack import rack_icons, rack_tiles
from pack_building_blocks import building_tiles
from pack_glass import glass_tiles
from pack_chests import chest_blocks, chest_tiles
from pack_biomes import biome_tiles
from pack_block_icons import block_icons
from pack_block_rigs import rig_block_tiles, with_rigs, write_rigs
from pack_farm_blocks import farm_tiles
from pack_break import break_tiles
from pack_fallback import fallback_icons
from pack_fittings import fitting_tiles
from pack_foliage import foliage_tiles
from pack_petals import petal_tiles
from pack_grass import grass_card_tiles
from pack_lantern import lantern_tiles
from pack_food import food_icons
from pack_gear import gear_tiles
from pack_fluids import lava_frames
from pack_extra import extra_tiles, tube_tiles
from pack_font import build as build_font
from pack_groves import grove_tiles
from pack_gui import gui_tiles
from pack_handdrawn import NAMES as HAND, NEW as HAND_ONLY, icons as hand_icons, item_originals, load as load_hand
from pack_icon_kit import kit_icons
from pack_icons32 import drawn32
from pack_item_looks import drop_icon, table_icons
from pack_fluid_fields import FLUID_COLORS
from pack_icons_native import conduit_icons, native_icons
import pack_ruin_icons
from pack_items import item_icons
from pack_machines import machine_tiles
from pack_machines_heavy import heavy_machine_tiles
from pack_player import player_tiles
from pack_creatures import creature_tiles
from pack_creature_models import write_creature_models
from entity_art import apply as apply_entity_art
from outfit_art import apply as apply_outfit_art
from pack_player_models import write_player_models
from pack_icons_index import write_icons
from pack_manifest import ICON_SOURCES, blocks, write_manifests
from pack_palette import TILE, save, upscale
from pack_plant_parts import plant_part_tiles
from pack_plant_plate import plate_tiles
from pack_factory_shell import factory_tiles
from pack_signal_blocks import signal_tiles
from pack_small_models import small_tiles
from pack_steam import steam_tiles
from pack_workshop import workshop_tiles
from pack_templates import templates
from pack_vault import vault_tiles
from pack_vault_icons import vault_icons
from pack_vault_native import vault_tiles_native
from pack_terrain import terrain_tiles, water_frames
from pack_plants import plant_tiles
from pack_charge import charge_tiles
from pack_props import FLAT_ICONS, MODEL_ICONS, prop_tiles
from pack_terrain_hd import terrain_tiles_hd
from pack_tech_blocks import tech_tiles
from pack_wild_plants import wild_tiles
from pack_world_hd import world_tiles_hd
from pack_site_hd import site_tiles_hd
from pack_fine import finer, hand_rounded, icon_material
from pack_fine_detail import refine, refine_all
from pack_surfaces import maps, with_emission, write_maps
from pack_specialty import specialty_tiles
from pack_flora_specialty import flora_specialty_tiles
from pack_frontier_hd import frontier_tiles_hd

def registered_items():
    """Items of the content crates; a data dependency only, nothing from their code."""
    items = []
    crates = Path(__file__).resolve().parent.parent / "crates"
    for path in sorted(crates.glob("*/data/*items*.json")) + sorted(crates.glob("*/data/themes/*.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        items += [i for i in data.get("items", []) if {"key", "category", "color"} <= set(i)]
    return items


# Items that the content crates register in code or under another kind: one name per line in
# pack_more_items/<theme>.txt, so branches of different themes never edit the same file.
MORE_ITEMS = tuple(dict.fromkeys(
    line.strip() for path in sorted((Path(__file__).resolve().parent / "pack_more_items").glob("*.txt"))
    for line in path.read_text(encoding="utf-8").splitlines() if line.strip() and not line.startswith("#")))


def shard_item_keys():
    """Keys of every shard item entry; a data dependency only."""
    keys = []
    for path in sorted((Path(__file__).resolve().parent.parent / "crates").glob("*/data/shards/*/shard.json")):
        keys += [e["id"].split(":", 1)[-1] for e in json.loads(path.read_text(encoding="utf-8"))["entries"] if e.get("kind") == "item"]
    return keys


def block_groups(size):
    """Still block tiles in three groups: drawn on the 16 px grid unless a finer painter exists, machines, and tubes."""
    legacy = {**terrain_tiles(), **extra_tiles(), **vault_tiles(), **prop_tiles(), **campfire_tiles(), **casting_tiles(), **chest_tiles(), **building_tiles(), **glass_tiles(), **grove_tiles(), **fitting_tiles(), **voyage_tiles(), **mainline_tiles()}
    legacy.update(charge_tiles())
    legacy.update(workshop_tiles())
    legacy.update(vault_tiles_native(size))
    legacy.update(plant_tiles(size))  # plants are drawn natively at every size
    legacy.update(specialty_tiles(size))
    legacy.update(flora_specialty_tiles(size))
    legacy.update(biome_tiles(size))
    legacy.update(wild_tiles(size))
    if size > TILE:  # terrain above 16 px is sampled finer, not enlarged
        legacy.update(terrain_tiles_hd(size))
        legacy.update(world_tiles_hd(size))
        legacy.update(site_tiles_hd(size))
        legacy.update(frontier_tiles_hd(size))
    machines = {
        **machine_tiles(size),
        **heavy_machine_tiles(size),
        **plant_part_tiles(size),
        **plate_tiles(size),
        **factory_tiles(size),
        **steam_tiles(size),
        **camera_tiles(size),
        **command_tiles(size),
        **vehicle_tiles(size),
        **hull_tiles(size),
        **tech_tiles(size, blocks()),
        **expedition_tiles(size),
        **small_tiles(size),
        **farm_tiles(size),
        **signal_tiles(size),
        **rack_tiles(size),
        **{n: upscale(img, max(1, size // img.width)) for n, img in rig_block_tiles(size).items()},  # 手画的整块贴图本来就大于一层
        **lantern_tiles(size),
    }
    return legacy, machines, tube_tiles(size)


FINER = (32, 64)  # sizes besides 16 that ship with the pack


def generate(out, size=16, repaint=None, changed=frozenset()):
    """`repaint(name, tile)` may replace every still block tile; icons of blocks then show the new tile.

    Originals in `art/textures/default` win over the script. Returns the names of those that differ from it;
    pass them as `changed` to a finer size so that it enlarges the ones without a drawing of their own."""
    if size % TILE:
        raise ValueError("size must be a multiple of 16")
    out, k = Path(out), size // TILE
    originals = {} if repaint else item_originals()  # 写任何文件之前读，否则会读到刚盖上的脚本图标
    own_art = set()
    if repaint or size == TILE:
        legacy, machines, tubes = block_groups(size)
    else:
        (legacy, machines, tubes), own_art = finer(block_groups, size)
    foliage = {**foliage_tiles(size), **petal_tiles(size), **grass_card_tiles(size)}
    # 手绘原稿只有 16 像素，盖在同名的脚本贴图上；更大的尺寸照原稿加细，改画的材质包仍用脚本画。
    hand = {} if repaint else {n: load_hand(n) for n in HAND}
    if repaint:
        machines.update({n: upscale(load_hand(n), k) for n in HAND_ONLY})
    elif size > TILE:
        hand = {n: refine(img, size, "casing", rounded=hand_rounded(n)) for n, img in hand.items()}
    machines.update(hand)
    tubes.update({n: hand[n] for n in hand if n in tubes})
    for name, img in block_art.tiles(size).items():  # art/blocks/ 里画过的盖过一切脚本贴图
        (foliage if name in foliage else machines)[name] = img
    if repaint:
        legacy = {n: upscale(i, size // i.width) for n, i in legacy.items()}
        legacy, machines, tubes, foliage = ({n: repaint(n, i) for n, i in group.items()} for group in (legacy, machines, tubes, foliage))
    for name, img in legacy.items():
        save(upscale(img, size // img.width), out / "textures" / "block" / (name + ".png"))
    for name, img in {**machines, **tubes}.items():
        save(img, out / "textures" / "block" / (name + ".png"))
    for name, img in foliage.items():  # two tiles wide, see pack_foliage, pack_petals and pack_grass
        save(img, out / "textures" / "block" / (name + ".png"))
    save(water_frames(size=size), out / "textures" / "block" / "water.png")
    save(lava_frames(size=size), out / "textures" / "block" / "lava.png")
    for name, img in break_tiles(size).items():
        save(img, out / "textures" / "block" / (name + ".png"))
    icon_tiles = {**{n: upscale(i, size // i.width) for n, i in legacy.items()}, **machines,
                  **tubes}  # isometric icons sample tiles at the target size
    drawn = {**item_icons(icon_tiles), **mainline_icons(icon_tiles), **vault_icons(icon_tiles, size), **rack_icons(icon_tiles, size)}
    drawn.update({name: icon_tiles[name] for name in FLAT_ICONS} | hand_icons() | hull_icons())
    drawn.update(table_icons(["omni_instrument", *("omni_core_" + k for k in "factory magic kitchen apiary expedition voyage village".split())], TILE))  # theme items with their own look
    native = {**kit_icons(size), **native_icons(size, FLUID_COLORS)}  # drawn at the target size; they replace the 16-native versions
    if size > TILE:  # a turned arm texture is only clean with room to rotate
        native.update(conduit_icons(icon_tiles))
    native.update(vehicle_kit_icons(size) | pack_ruin_icons.icons(size))
    native.update(food_icons(size, shard_item_keys()))  # foods: outlined, saturated, any size
    for name in native:
        drawn.pop(name, None)
    hand_drawn = set(drawn) | set(native) | set(ICON_SOURCES)
    # Hand-drawn icons win; registered items still without one get a category fallback.
    drawn.update(fallback_icons(registered_items(), hand_drawn | pack_ruin_icons.theme_keys().intersection(shard_item_keys()), size))
    skins = [creature_tiles, player_tiles, villager_tiles, gear_tiles]  # they ride the icon table, so the client finds them by key
    worn = {name: img for tiles in skins for name, img in tiles(size).items()}
    if size > TILE and not repaint:
        small = {name: img for name, img in drawn.items() if img.width == TILE} | rack_icons(icon_tiles, TILE)
        drawn = refine_all(drawn, [small], size, icon_material, lambda name: True)
        worn = refine_all(worn, [{name: img for tiles in skins for name, img in tiles(TILE).items()}], size, icon_material)
    for name, img in drawn.items():  # 16-native icons are enlarged, native-size ones are kept
        save(upscale(img, size // img.width), out / "textures" / "item" / (name + ".png"))
    for name, img in native.items():
        save(img, out / "textures" / "item" / (name + ".png"))
    for name, img in worn.items():
        save(img, out / "textures" / "item" / (name + ".png"))
    for name, img in gui_tiles(size).items():
        save(img, out / "textures" / "gui" / (name + ".png"))
    atlas, advance = build_font()
    save(upscale(atlas, k), out / "font" / "default.png")
    painted = set()
    if not repaint:  # block colors first: surface maps and block icons are made from them
        painted = texture_art.overlay(out, size=size, only=texture_art.block_color, changed=changed)
    # Surfaces are judged on the shipped 16 px tiles; larger tiles share those maps.
    shipped = Path(__file__).resolve().parent.parent / "assets/packs/default/textures/block"
    surfaces = maps(out / "textures" / "block", block_art.table(blocks()), *(() if size == TILE else (shipped, own_art.__contains__, not repaint)), script=blocks())
    write_maps(out / "textures" / "block", surfaces)
    write_manifests(out, advance, size, templates(), with_rigs(with_emission(block_art.table(blocks()), surfaces)))
    write_rigs(out)
    write_creature_models(out)
    write_player_models(out)
    apply_entity_art(out, size)  # art/ 里的生物和人物盖过脚本造型，要在图标表之前
    apply_outfit_art(out)
    # Block items without a hand-drawn icon, and every prop: an isometric view of the block itself.
    modeled = block_icons(out, registered_items(), hand_drawn, size, [*MODEL_ICONS, *chest_blocks()])
    for name, img in modeled.items():
        save(upscale(img, size // img.width), out / "textures" / "item" / (name + ".png"))
    # Every other item takes a shape and a material from the table.
    done = {*drawn, *native, *modeled, *ICON_SOURCES}
    table = table_icons([k for k in dict.fromkeys([*shard_item_keys(), *MORE_ITEMS]) if k not in done], size)
    for name, img in table.items():
        save(img, out / "textures" / "item" / (name + ".png"))
    if size > TILE:
        redrawn = {n: upscale(i, size // i.width) for n, i in drawn32(originals).items()}  # 手工重画过的不走脚本加细
        originals = {**refine_all(originals, [originals], size, icon_material, lambda name: True), **redrawn}
    for name, img in originals.items():  # 物品原稿盖过上面任何脚本图标
        save(upscale(img, size // img.width), out / "textures" / "item" / (name + ".png"))
    for name, source in ICON_SOURCES.items():  # 放在原稿之后：抄的是最终的图
        (out / "textures" / "item" / (name + ".png")).write_bytes(
            (out / "textures" / (source + ".png")).read_bytes())
    write_icons(out, size, {name: drop_icon(name) for name in table if name != "parcel"})
    if not repaint:
        painted |= texture_art.overlay(out, size=size, changed=changed)
    return painted


def generate_finer(out, size, changed=frozenset()):
    """Only the textures of one finer size: block table, models, font and interface art stay those of the pack."""
    dest = Path(out) / "sizes" / str(size)
    with tempfile.TemporaryDirectory() as tmp:
        generate(tmp, size, changed=changed)
        shutil.rmtree(dest, ignore_errors=True)
        for kind in ("block", "item"):
            shutil.copytree(Path(tmp) / "textures" / kind, dest / "textures" / kind)


if __name__ == "__main__":
    args = sys.argv[1:]
    size = int(args[args.index("--size") + 1]) if "--size" in args else None
    paths = [a for i, a in enumerate(args) if not a.startswith("--") and (i == 0 or args[i - 1] != "--size")]
    out = paths[0] if paths else "assets/packs/default"
    changed = generate(out, size or TILE)
    if size is None:  # after the small tiles: the finer surfaces are judged on those
        with tempfile.TemporaryDirectory() as fresh:  # 原地那份里还留着上次盖的原件，比不出哪些和脚本画的不一样
            changed = generate(fresh)
        with ProcessPoolExecutor(len(FINER)) as pool:
            list(pool.map(generate_finer, [out] * len(FINER), FINER, [changed] * len(FINER)))
