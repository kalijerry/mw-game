"""Tiles for the remaining registered blocks: bedrock, red sand, extra ores,
ore roots, specialty plants and utility blocks."""
from pack_machines import AMBER, STEEL, TEAL, casing
from pack_decor import decor_tiles
from pack_fluid_fields import fluid_field_tiles
from pack_parts import VAULT_LINES
from vault_blocks_data import DYED_LINES
from pack_tags import tag_tiles
from pack_fluids import fluid_tiles
from pack_frontier import frontier_tiles
from pack_ruins import ruin_tiles
from pack_world import world_tiles
from pack_solar import solar_tiles
from pack_strata import strata_tiles
from pack_tubes import TIERS, tube_arm, tube_core, tube_cube3d, flow_arrow, tube_glow3d, tube_rail3d, tube_ring
from pack_palette import RAMPS, TILE, new_tile, pick
from pack_terrain import ORES, _art, _rows, ore, red_sand_ramp, sand, stone

ROOT_COLORS = ("iron", "copper", "coal", "tin", "quartz")


LINE_RAMPS = {**{key: "violet" for key in VAULT_LINES},
              **{"vault_" + key: ramp for key, ramp in DYED_LINES}}

_BEDROCK = _rows(
    "0432001432003421 1210002310001210", "0000343200120000 0431012000343201",
    "0210000034210120 0000432101200000", "3421012000004321 1200034310101210",
    "0000002104320000 0343200002100342", "0121001200000120 0000432101200000",
    "1200210003432012 0000001201210000", "0432103421000431 0210001210000210",
)


def bedrock():
    """Rugged high-contrast interlocking dark bedrock chunks with stark crevices."""
    pal = [RAMPS["coal"][0], RAMPS["basalt"][0], RAMPS["basalt"][2], RAMPS["slate"][2], RAMPS["slate"][4]]
    return _art(_BEDROCK, pal)


def red_sand():
    """Warm wind-rippled terracotta desert sand matching the horizontal sand layout."""
    src = sand()
    base = RAMPS["sand"]
    red = red_sand_ramp()
    cmap = {base[i]: red[i] for i in range(len(base))}
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            img.putpixel((x, y), cmap.get(src.getpixel((x, y)), red[2]))
    return img


def ore_root(i):
    """Ore tile with a cleanly socketed glowing crystal heart: the unmined root of a deposit."""
    img = ore(ROOT_COLORS[i]) if ROOT_COLORS[i] in ORES else stone()
    ramp = RAMPS[ROOT_COLORS[i]]
    for y in range(4, 12):
        for x in range(4, 12):
            d = abs(x - 7.5) + abs(y - 7.5)
            if 3.5 < d <= 4.5:
                img.putpixel((x, y), RAMPS["slate"][0])
            elif d <= 3.5:
                img.putpixel((x, y), ramp[4] if d <= 1.2 else ramp[3] if x <= 7 and y <= 7 else ramp[2] if d <= 2.6 else ramp[1])
    return img


def crystals():
    """Cluster of faceted red crystal spires rising from a dark base."""
    img, c = new_tile(), RAMPS["crystal"]
    for bx, top, half in ((4, 7, 1), (8, 3, 2), (12, 8, 1)):
        for y in range(top, 15):
            w = min(half, (y - top) // 3)
            for x in range(bx - w, bx + w + 1):
                if 0 <= x < TILE:
                    px = c[4] if (y == top or (x == bx - w and y < top + 3)) else c[3] if x < bx else c[2] if x == bx else c[1]
                    img.putpixel((x, y), px)
    return img


def vine():
    """Hanging leafy vine strands with readable pixel leaf clusters."""
    rows = _rows(
        "..23..23...23... ..12..12...12...", ".342...34...34.. ..21..21...21...",
        "..12..23..23.... ..23..34...34...", "...34..12..12... ...21..21..21...",
        "..23..23...23... ..34..12...34...", "..12..34...12... ...2...23...2...",
        "..23...1....2... ...1.............", "................ ................",
    )
    return _art(rows, RAMPS["vine"])


def frost_moss():
    """Crisp icy crystal tufts growing across the bottom edge."""
    rows = _rows(
        "................ ................", "................ ................",
        "................ ................", "................ ................",
        "................ ....4....4......", "...43..4..34...4 .3432.34.23..34.",
        "43221.323.123.32 322112212112.212", "1211011211121110 0100001000100000",
    )
    return _art(rows, RAMPS["frost"])


def glass():
    """Crisp light-framed glass with subtle corner notches and delicate diagonal glints."""
    img, c = new_tile(), RAMPS["glass"]
    for i in range(TILE):
        top_bot = c[3] if 1 <= i <= 14 else c[1]
        img.putpixel((i, 0), top_bot)
        img.putpixel((i, 15), c[1] if 1 <= i <= 14 else c[0])
        img.putpixel((0, i), c[3] if 1 <= i <= 14 else c[1])
        img.putpixel((15, i), c[1] if 1 <= i <= 14 else c[0])
    for p in ((1, 1), (14, 1), (1, 14), (14, 14)):
        img.putpixel(p, c[2])
    for x, y in ((3, 5), (4, 4), (5, 3), (4, 5), (10, 12), (11, 11), (12, 10)):
        img.putpixel((x, y), c[4] if (x + y) % 2 == 0 else c[3])
    return img


def torch():
    """Crisp wooden torch stick with iron collar and warm layered glowing flame head."""
    img = new_tile()
    for y in range(8, 16):
        img.putpixel((7, y), RAMPS["bark"][3] if y > 8 else RAMPS["coal"][2])
        img.putpixel((8, y), RAMPS["bark"][1] if y > 8 else RAMPS["coal"][1])
    for x, y, ci in (
        (7, 2, 4), (7, 3, 4), (8, 3, 3),
        (6, 4, 3), (7, 4, 4), (8, 4, 3), (9, 4, 2),
        (6, 5, 2), (7, 5, 4), (8, 5, 3), (9, 5, 2),
        (6, 6, 1), (7, 6, 3), (8, 6, 2), (9, 6, 1),
        (7, 7, 1), (8, 7, 0),
    ):
        img.putpixel((x, y), AMBER[ci])
    return img


def tank_side():
    img = casing(16, "side").image()
    for y in range(3, 13):
        for x in range(4, 12):
            wave = 0.3 + (0.35 if y > 6 else 0.0) + (0.1 if x % 3 == 0 else 0.0)
            img.putpixel((x, y), pick(TEAL, wave))
    for x in range(4, 12):
        img.putpixel((x, 2), STEEL[4])
        img.putpixel((x, 13), STEEL[0])
    return img


def _solid(name, size, ramp, tier):
    """Opaque textures for the 3D boxes; the `_core` and `_arm` strips stay for the 2D fallback."""
    return {name + "_rail": tube_rail3d(size, tier), name + "_cube": tube_cube3d(size, ramp, tier),
            name + "_glow": tube_glow3d(size, ramp, tier)}


def tube_tiles(size=16):
    """Tiered cables and pipes: textures named <kind>_t<tier>_core and _arm."""
    kinds = {"cable": RAMPS["amber"], "pipe": RAMPS["tubegreen"], "fluid_pipe": RAMPS["water"]}
    tiles = {}
    for kind, ramp in kinds.items():
        for tier in range(TIERS):
            tiles[f"{kind}_t{tier}_core"] = tube_core(size, ramp, tier, kind)
            tiles[f"{kind}_t{tier}_arm"] = tube_arm(size, ramp, tier, kind)
            tiles.update(_solid(f"{kind}_t{tier}", size, ramp, tier))
    for tier in range(TIERS):
        tiles[f"tube_ring_t{tier}"] = tube_ring(size, tier)
    tiles["flow_arrow"] = flow_arrow(size)
    for key, color in LINE_RAMPS.items():  # storage lines: violet or dyed core, same black-steel lattice
        kind, tier = VAULT_LINES["_".join(key.split("_")[:3])]
        ramp = RAMPS[color]
        tiles[key + "_core"] = tube_core(size, ramp, tier, kind)
        tiles[key + "_arm"] = tube_arm(size, ramp, tier, kind)
        tiles.update(_solid(key, size, ramp, tier))
    tiles.update(tag_tiles(size))
    tiles.update(solar_tiles(size))
    return tiles


def extra_tiles():
    tiles = {"bedrock": bedrock(), "red_sand": red_sand(), "glass": glass(),
             "specialty_red_crystal": crystals(), "specialty_resin_vine": vine(),
             "specialty_frost_moss": frost_moss(), "torch": torch(),
             "tank_side": tank_side(), "tank_top": casing(16, "top").image()}
    for i in range(5):
        tiles[f"ore_root_{i}"] = ore_root(i)
    # outer deposits reuse the home hearts
    for i, like in ((5, 3), (6, 2), (7, 1), (8, 4), (9, 0), (10, 3)):
        tiles[f"ore_root_{i}"] = ore_root(like)
    tiles.update(decor_tiles())
    tiles.update(strata_tiles())
    tiles.update(fluid_field_tiles())
    tiles.update(world_tiles())
    tiles.update(ruin_tiles())
    tiles.update(fluid_tiles())
    tiles.update(frontier_tiles())
    return tiles
