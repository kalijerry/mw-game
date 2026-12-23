"""Which material of `pack_hd` a tile of the pixel pack is; None keeps the pixel tile as it is."""
import re

RULES = [(material, re.compile(pattern)) for material, pattern in (
    ("sward", r".+_sward"),
    ("leaf", r"leaves(_[a-z]+)?"),
    ("chiseled", r"deco_\w*chiseled"),
    ("brick", r"(\w+_)?brick(_cracked)?|deco_aged_cobble|ceramic_tile|tile_ceramic"),
    ("wood", r"planks(_resin)?|dark_wood|harmony_wood_planks|reef_bridge_plank"),
    ("bark", r"(harmony_wood_)?log(_[a-z]+)?_side"),
    ("rings", r"(harmony_wood_)?log(_[a-z]+)?_(top|end)"),
    ("ore", r"ore_(?!root)\w+"),
    ("stone", r"stone|basalt|bedrock|deep_stone|limestone|marble|moss_stone|cooled_basalt|glassy_rock|permafrost|"
              r"rubble|\w+_rock|outcrop_\w+"),
    ("soil", r"dirt|(red_)?sand|gravel|silt|clay|soil_\w+|topsoil_loam|farmland(_rich)?_top|casting_sand|"
             r"regolith_t\d|realm_ground_\d|clump_crust|reef_tundra_soil|snow|biome_surface_\w+_side"),
    ("grass", r"grass_top|grass_side_overlay|biome_surface_\w+"),
    ("metal", r"(iron|copper|metal)_block|deco_crystal_block"),
)]


def material(name):
    return next((found for found, pattern in RULES if pattern.fullmatch(name)), None)
