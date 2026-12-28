"""Every block tile above 16 px, in the style of the small tiles.

Tiles with a finer painter are drawn by it. The rest are painted on the 16 px grid and go through
`pack_fine_detail.refine` with the material that `MATERIALS` names for them."""
import re

from pack_block_rigs import rig_block_tiles
from pack_building_blocks import building_tiles
from pack_fine_detail import refine_all
from pack_fine_props import fine_props
from pack_fine_terrain import fine_tiles
from pack_fine_trees import tree_tiles
from pack_flats import flats
from pack_glass import glass_tiles
from pack_groves import grove_tiles
from pack_palette import TILE, upscale

# Tiles without a finer painter. The first matching line wins.
MATERIALS = [(re.compile(pattern), material) for pattern, material in (
    (r"rig_(dull|hot|ember|fire)", "embers"),
    (r"break_stage_\d+|lamp_(glow|red|green|white|grow)|campfire_flame.*|torch_flame|solar_.*|tag_.*|flow_arrow|signal_led.*|rig_.*|(cinder|sanctum|return)_portal|sanctum_crystal|sanctum_pedestal_lit_top", "light"),
    (r"tech_.*|.*_ring_t\d|monitor_front|rack_.*|camera_.*|command_post_.*|signal_top_.*|plant_window|exp_.*|work_depot_.*", "panel"),
    ((r"drawer_front_\d|notice_board|table_top|empty_frame|map_chart|louver|reef_bridge_plank|vehicle_blade|hay_bale_side"
      r"|(skep|wild_hive)_.*|hay_bale_top"), "wood"),
    (r"door_(wood|oak|paper).*|hatch_wood|cabinet_front|factory_plant_(siding|roof)", "upright"),
    (r"carpet_.*|cloth_.*|curtain_cloth|blanket|target|vehicle_(seat|cloth|skin)", "cloth"),
    (r"bedrock|.*basalt|.*sand|soil_.*|farmland.*|ore_.*|.*stone.*|rubble|.*brick.*|tnt_.*|ruin_.*|vault_.*(slate|cracked).*|sanctum_pedestal_(side|top)", "stone"),
    ((r"(chest|freq|safe|door|vehicle|voyage|dock|tank|factory|signal|plant|vault|tube|sink|stripe|warning|steam)_.*|hazard|bronze_cast"
      r"|.*(iron|steel|copper|pipe|cable).*"), "metal"),
    (r".*", "plain"))]
# Tiles whose diagonals and discs look better smooth than in steps.
ROUNDED = re.compile(r"hazard|stripe_floor|warning_sign|target|(skep|wild_hive)_front|voyage_(drill|hull|beacon|mast|nose|pad)|door_lock|safe_front"
                     r"|tech_.*|break_stage_\d+|.*flame.*|dock_.*|tnt_.*|plate|blanket|bedrock")
STRAPPED = re.compile(r"chest(_copper)?_(front|side|top)")  # their surface rule knows the straps of the small tile only
CAGED = re.compile(r"(signal|indicator)_lamp.*")  # the bars over the light exist in the finer drawing only


def material_of(name):
    return next(material for pattern, material in MATERIALS if pattern.fullmatch(name))


def hand_rounded(name):
    """Whether a hand-drawn tile may get smooth diagonals; a grid of small pieces would turn into scales."""
    return not re.search("lattice|coil|core", name)


def painted_tiles(size):
    """Tiles with a painter of their own for large sizes."""
    groves = {n: img for n, img in grove_tiles(size).items() if img.width == size}
    used = rig_block_tiles(size)
    painted = {n: img for n, img in used.items() if n.startswith("rig_art_")}  # 手画的整块贴图按原画，不再加细
    rigs = refine_all({n: img for n, img in used.items() if n not in painted}, [rig_block_tiles()], size, material_of)
    drawn = {**fine_tiles(size), **flats(size), **building_tiles(size), **glass_tiles(size), **groves, **tree_tiles(size), **fine_props(size), **rigs}
    return {name: upscale(img, size // img.width) for name, img in drawn.items()} | painted  # one plain color stays small until here


def finer(groups_at, size):
    """The three tile groups at `size`, and the names of those whose surface follows the finer drawing.
    `groups_at(size)` draws the groups; a tile that is only an enlarged smaller one is refined instead."""
    smaller = [groups_at(s) for s in (32, TILE) if s < size]
    painted, out = painted_tiles(size), []
    for i, group in enumerate(groups_at(size)):
        rest = {n: img for n, img in group.items() if n not in painted}
        fine = refine_all(rest, [groups[i] for groups in smaller], size, material_of, lambda name: bool(ROUNDED.fullmatch(name)))
        out.append({name: painted[name] if name in painted else fine[name] for name in group})
    names = {name for group in out for name in group}
    return out, {n for n in names if CAGED.fullmatch(n) or n in painted and not STRAPPED.fullmatch(n)}


# Icons and the skins of people and creatures.
WORN = (("metal", r"player_.*_metal"), ("skin", r".*_(face|skin|eye|hair|glove|head.*)|creature_hurt"), ("fur", r"creature_.*"), ("cloth", r"(mob|player|villager)_.*|letter|paper|.*_scroll|.*_log|village_invite|route_ledger"),
        ("panel", r"rack_.*"), ("metal", r".*hopper|crafter|cable_.*|bronze_.*|solar_.*|fusion_forge|disenchant_basin"), ("wood", r"archive_shelf|bow|crossbow|crop_stick|fishing_rod|arrow_.*"))


def icon_material(name):
    return next((material for material, pattern in WORN if re.fullmatch(pattern, name)), "plain")
