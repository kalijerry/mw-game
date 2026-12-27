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
from pack_villager import villager_tiles
from pack_camera_blocks import camera_tiles
from pack_campfire import campfire_tiles
from pack_casting import casting_tiles
from pack_command_blocks import command_tiles
from pack_vehicle_blocks import vehicle_tiles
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
from pack_mobs import mob_tiles
from pack_player import player_tiles
from pack_creatures import creature_tiles
from pack_creature_models import write_creature_models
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


# Items that the content crates register in code or under another kind.
MORE_ITEMS = ("dry_lumber", "veneer", "plywood", "fiberboard", "treated_timber", "bread", "wooden_hoe", "trough", "pen_fence", "raw_meat", "cooked_egg", "wooden_sword", "iron_sword", "hot_iron_ingot", "rail_loco_steam", "rail_loco_diesel", "rail_loco_electric", "rail_wagon_bulk", "rail_wagon_tank", "rail_wagon_cold", "rail_wagon_container", "rail_wagon_long",
              "hot_copper_ingot", "tungsten_concentrate", "tungsten_oxide",
              "nickel_master_alloy", "superalloy_ingot", "wax_pattern", "ceramic_shell", "cast_blade", "gating_scrap", "turbine_blade",
              "fiber_preform", "optical_fiber", "waveguide_blank", "waveguide_chip", "laser_source", "optical_module", "optical_scrap", "mix_glass_batch", "mix_silicon_charge", "mix_sulfur_coal", "compute_unit", "nitro_compound", "gypsum",
              "titanium_sand", "titanium_sponge", "titanium_cake", "magnesium", "magnesium_chloride", "raw_silicon", "polysilicon", "quartz_crucible", "chloride_residue", "yellowcake", "depleted_uranium", "uranium_pellet", "high_level_waste", "vitrified_waste", "lithium_target", "basalt_dust",
              "dense_frame", "dense_block", "dense_matrix",
              "works_link_card", "works_solver", "mine_rail_crate", "harbor_crate", "remote_station_crate", "sea_bridge_crate", "capsule_shell", "capsule_beacon", "launch_rail", "catch_ring",
              "star_forge_ash", "compressed_ash", "confinement_ring", "degenerate_matter",
              "confinement_ring_t2", "confinement_ring_t3", "degenerate_matter_t2", "degenerate_matter_t3",
              "copper_charge", "copper_matte", "blister_copper", "copper_anode", "copper_cathode", "copper_foil", "copper_busbar",
              "water_sludge", "sludge_cake",
              "cement_feed", "raw_meal", "hot_meal", "calcined_meal", "clinker_hot", "clinker", "cement",
              "silicon_brick", "pv_junction", "pv_cell", "pv_junction_coated", "pv_cell_fine",
              "panel_filmed", "panel_exposed", "panel_array", "panel_cell", "panel_module", "panel_lit", "panel_thin",
              "display_panel", "display_panel_fine",
              "servo_motor", "joint_reducer", "flat_coil", "joint_module", "sensor_head", "carrier_untested", "builder_untested", "robot_carrier", "robot_builder",
              "rocket_tank", "rocket_tank_printed", "rocket_engine_raw", "rocket_engine", "rocket_stage", "rocket_booster", "rocket_booster_used",
              "collector_satellite", "propellant_can", "rocket_sounding", "rocket_carrier", "rocket_reusable",
              *("orb_" + k for k in "ring hub hub_ship datum bus grid grid_ship voltage stack air air_ship pressure isolator lab lab_ship blank rack battery power_ship flask ice ice_ship seed crucible crystal_ship crystal preform spool fiber_ship fiber charge ampoule alloy_ship alloy gauge reference".split()),
              "clump_chart_a", "clump_chart_b", "clump_chart_c", "clump_chart_d", "survey_probe", "drill_bit_heavy", "vehicle_drone_used", "rocket_survey", "rocket_miner_a", "rocket_miner_b", "rocket_miner_c", "rocket_miner_d", "rocket_miner_a_heavy", "rocket_miner_b_heavy", "rocket_miner_c_heavy", "rocket_miner_d_heavy",
               "aero_skin", "fuselage_section", "fuselage_painted", "airframe_joined", "plane_untested", "carbon_tow", "composite_green",
              "server_node", "server_node_optical", "nano_catalyst_ni", "nano_catalyst_fe", "cnt_short_soot", "cnt_forest", "graphene_foil", "nanotube_short", "nanotube_long", "graphene_sheet", "conductive_filler", "nanotube_filament", "prepreg", "bagged_beam", "bagged_panel", "cured_beam", "cured_panel", "trimmed_beam", "trimmed_panel", "composite_beam", "composite_panel", "flawed_laminate", "composite_offcut", "chopped_fiber", "industrial_strain", "crude_enzyme", "enzyme_prep", "bioplastic_resin", "dead_cells", "gel_scaffold", "seeded_scaffold", "raw_tissue", "mature_tissue", "electrode_array", "neural_tissue", "processor_schedule", "processor_vision", "processor_predict", "am_raw_ti", "am_raw_ni", "am_raw_al", "am_fine_ti", "am_fine_ni", "am_fine_al", "am_coarse_ti", "am_coarse_ni", "am_coarse_al", "am_used_ti", "am_used_ni", "am_aged_ni", "am_green_blade", "am_green_injector", "am_green_exchanger", "am_green_shell", "am_dense_blade", "am_dense_injector", "am_dense_exchanger", "am_dense_shell", "am_injector", "am_exchanger", "am_joint_shell", "am_injector", "am_exchanger", "am_joint_shell",
              "warp_seg_structure", "warp_seg_power", "warp_seg_control", "warp_seg_assembly", "medal_warp_gate",
              "tungsten_platinum_powder", "tungsten_platinum_green", "tungsten_platinum_billet", "tungsten_platinum_shell",
              "ceramic_green", "ceramic_substrate", "rotor_blank", "rotor_ground",
              "warp_truss", "warp_footing", "warp_ring_rail", "warp_window", "warp_bus", "warp_reserve", "warp_trickle", "warp_fuel_gland",
              "warp_logic", "warp_field_board", "warp_console", "warp_solver", "warp_aligner", "warp_rigger", "warp_hauler", "warp_pusher",
              "carbon_black", "anode_block", "anode_butt", "raw_rubber", "rubber_gasket", "tube_bulb", "tube_filament", "tube_unaged",
              "optical_batch", "optical_blank", "ground_blank", "polishing_powder", "polish_slurry", "polished_flat", "fine_blank", "checked_flat", "lens_scrap", "film_hr_gas", "film_hr_crystal", "film_hr_diode", "film_split_gas", "film_split_crystal", "film_split_diode", "lens_ar", "litho_objective", "gas_tube", "ti_sapphire", "diode_chip", "resonator_gas", "resonator_crystal", "resonator_diode", "washed_coal", "fireclay", "grog", "green_fireclay_brick", "green_silica_brick", "silica_brick", "magnesia", "magnesia_brick", "hot_coke", "sinter", "dried_fireclay_brick",
              "ferrochrome", "ferronickel", "refining_slag", "stainless_strip", "annealed_strip", "heating_element", "lubricating_grease", "warp_hull", "warp_cold", "warp_grating", "warp_lifter", "flexspline_blank", "flexspline", "stellar_ring_blank", "stellar_ring_cryo", "stellar_bearing", "stellar_ribbon", "stellar_core", "warp_seg_structure_light", "warp_seg_structure_rework", "warp_seg_power_rework", "warp_seg_control_rework", "warp_seg_assembly_rework")
# 铂族分离、稀土磁钢、纺织（单独追加，少和别的主题撞同一行）。
MORE_ITEMS += ("anode_slime", "slime_residue", "pgm_insoluble", "rhodium_iridium_residue", "powder_palladium", "powder_rhodium", "powder_iridium", "powder_osmium", "powder_ruthenium",
               "rare_earth_concentrate", "light_earth_mix", "heavy_earth_mix", "oxide_neodymium", "oxide_cerium", "oxide_dysprosium", "oxide_yttrium", "magnet_blank", "magnet_rare_earth", "motor_rare_earth", "refrigerant_cylinder", "hard_iron_ingot", "retted_fiber", "fine_yarn", "canvas", "filter_cloth", "insulating_tape", "drive_belt", "bleached_cloth", "well_bit_soft", "well_bit_medium", "well_bit_hard", "well_mud_light", "well_mud_heavy", "well_casing", "well_gauge", "ferrosilicon", "ingot_silicon_steel", "silicon_steel_hot", "silicon_sheet_thick", "silicon_sheet_thin", "silicon_sheet_motor", "silicon_sheet_motor_thin", "silicon_sheet_oriented", "stator_lamination", "rotor_lamination", "stator_lamination_thin", "rotor_lamination_thin", "silicon_scrap", "motor_core", "motor_core_thin", "transformer_core", "insulating_varnish", "heat_varnish", "silicone_varnish", "enameled_copper", "enameled_aluminum", "coil_copper", "coil_aluminum", "winding_untested_copper", "winding_untested_aluminum", "winding_copper", "winding_aluminum", "winding_heat", "winding_silicone", "motor_bearing", "motor_raw", "motor_constant", "motor_hoist", "motor_speed", "lifting_magnet", "zinc_salt", "nickel_salt", "chrome_salt", "anodize_electrolyte", "pickle_bath", "spent_pickle", "iron_salt", "galvanized_plate", "nickel_plated_plate", "chrome_roll", "anodized_plate", "chrome_sludge", "nickel_sludge")
# 焊接厂的焊材、坡口件和焊缝。
MORE_ITEMS += ("electrode_wet", "stick_electrode", "electrode_stub", "welding_wire", "saw_flux", "prep_plate", "prep_thick", "prep_pipe", "prep_hot", "weld_plate", "weld_rough", "weld_thick_hot", "weld_thick", "weld_pipe", "flawed_plate_weld", "flawed_thick_weld", "flawed_pipe_weld", "welded_member", "sound_plate", "pressure_weld", "sound_pipe")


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
        **tech_tiles(size, blocks()),
        **expedition_tiles(size),
        **small_tiles(size),
        **farm_tiles(size),
        **signal_tiles(size),
        **rack_tiles(size),
        **{n: upscale(img, size // TILE) for n, img in rig_block_tiles().items()},
        **lantern_tiles(size),
    }
    return legacy, machines, tube_tiles(size)


FINER = (32, 64)  # sizes besides 16 that ship with the pack


def generate(out, size=16, repaint=None):
    """`repaint(name, tile)` may replace every still block tile; icons of blocks then show the new tile."""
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
    drawn.update({name: icon_tiles[name] for name in FLAT_ICONS} | hand_icons())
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
    skins = [mob_tiles, creature_tiles, player_tiles, villager_tiles, gear_tiles]  # they ride the icon table, so the client finds them by key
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
    # Surfaces are judged on the shipped 16 px tiles; larger tiles share those maps.
    shipped = Path(__file__).resolve().parent.parent / "assets/packs/default/textures/block"
    surfaces = maps(out / "textures" / "block", blocks(), *(() if size == TILE else (shipped, own_art.__contains__, not repaint)))
    write_maps(out / "textures" / "block", surfaces)
    write_manifests(out, advance, size, templates(), with_rigs(with_emission(blocks(), surfaces)))
    write_rigs(out)
    write_creature_models(out)
    write_player_models(out)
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


def generate_finer(out, size):
    """Only the textures of one finer size: block table, models, font and interface art stay those of the pack."""
    dest = Path(out) / "sizes" / str(size)
    with tempfile.TemporaryDirectory() as tmp:
        generate(tmp, size)
        shutil.rmtree(dest, ignore_errors=True)
        for kind in ("block", "item"):
            shutil.copytree(Path(tmp) / "textures" / kind, dest / "textures" / kind)


if __name__ == "__main__":
    args = sys.argv[1:]
    size = int(args[args.index("--size") + 1]) if "--size" in args else None
    paths = [a for i, a in enumerate(args) if not a.startswith("--") and (i == 0 or args[i - 1] != "--size")]
    out = paths[0] if paths else "assets/packs/default"
    generate(out, size or TILE)
    if size is None:  # after the small tiles: the finer surfaces are judged on those
        with ProcessPoolExecutor(len(FINER)) as pool:
            list(pool.map(generate_finer, [out] * len(FINER), FINER))
