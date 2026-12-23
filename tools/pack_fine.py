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
from pack_glass import glass_tiles
from pack_groves import grove_tiles
from pack_palette import upscale

# The first matching line wins.
MATERIALS = [(re.compile(pattern), material) for pattern, material in (
    (r"break_stage_\d+|lamp_glow|lamp_(?!off).*|campfire_flame.*|torch_flame|furnace_fire|solar_.*|tag_.*|flow_arrow|dimmed_.*|water.*|lava.*", "light"),
    ((r"chest(_copper)?_(front|side|top)|drawer_front_\d|notice_board|table_top|.*planks.*|ladder.*|empty_frame|map_chart|louver|voyage_crate"
      r"|workbench_(top|edge|drawer)|bench_board|hay_bale_side"), "wood"),
    (r"door_(wood|oak|paper).*|hatch_wood|cabinet_front|log_.*|dark_wood|workbench_(side|leg)|factory_plant_(siding|roof)|harmony_wood.*", "upright"),
    (r"carpet_.*|cloth_.*|curtain_cloth|blanket|linen|burlap|rope.*|target|dye_.*|vehicle_(seat|cloth|skin)|rig_(leather|canvas)|wool_.*", "cloth"),
    (r"skep_.*|wild_hive_.*|hay_bale_top", "wood"),
    ((r"bedrock|.*basalt.*|.*sand|soil_.*|farmland.*|ore_.*|outcrop_.*|.*stone.*|rubble|.*brick.*|terracotta|coal_block|furnace_.*|.*_rock|concrete"
      r"|biome_.*|ruin_.*|deco_.*|vault_(wall|floor|ceiling).*|dirt.*|clay|snow.*|sponge|soot|reef_.*|realm_.*|regolith.*|silt|permafrost"), "stone"),
    ((r".*(tech_|machine|chest_|freq_|iron|steel|copper|titanium|brass|safe|door_|vehicle_|voyage_|dock_|tank_|command_|camera_|factory_|exp_|rack_"
      r"|signal_|plant_|grate|monitor|bar_|hull|vent|pipe|tube|cable|gold|sink|warning|hazard|stripe|vault_).*"), "metal"),
    (r".*", "plain"))]


def material_of(name):
    return next(material for pattern, material in MATERIALS if pattern.fullmatch(name))


def painted_tiles(size):
    """Tiles with a painter of their own for large sizes."""
    groves = {n: img for n, img in grove_tiles(size).items() if img.width == size}
    drawn = {**fine_tiles(size), **building_tiles(size), **glass_tiles(size), **groves, **tree_tiles(size), **fine_props(size), **rig_block_tiles(size)}
    return {name: upscale(img, size // img.width) for name, img in drawn.items()}  # one plain color stays small until here


def finer(groups, coarse, size):
    """The three tile groups at `size`, and the names of the tiles that were painted for it. `coarse` holds the
    same groups at 16 px: a tile that is only its enlarged small version is refined instead."""
    painted, out = painted_tiles(size), []
    for group, small in zip(groups, coarse):
        fine = refine_all({n: img for n, img in group.items() if n not in painted}, small, size, material_of)
        out.append({name: painted[name] if name in painted else fine[name] for name in group})
    return out, set(painted)


# Icons and the skins of people and creatures.
WORN = (("skin", r".*_(face|skin|eye|hair|glove|head.*)|creature_hurt"), ("fur", r"creature_.*"), ("cloth", r"(mob|player|villager)_.*|letter|paper|.*_scroll|.*_log|village_invite|route_ledger"),
        ("metal", r"rack_.*|.*hopper|crafter|cable_.*|bronze_.*|solar_.*|fusion_forge|disenchant_basin"), ("wood", r"archive_shelf|bow|crossbow|crop_stick|fishing_rod|arrow_.*"))


def icon_material(name):
    return next((material for material, pattern in WORN if re.fullmatch(pattern, name)), "plain")
