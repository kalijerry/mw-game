"""The table of building blocks: which `pack_masonry` pattern and material each one uses.

Every name is a content shard block that would otherwise show a machine shell. Names
and shapes only; the drawing lives in `pack_masonry` and `pack_terrain`."""
import json
from pathlib import Path

from PIL import Image

import pack_masonry as m
from pack_lantern import lantern_blocks
from pack_palette import RAMPS, blend, h
from pack_patterns import SMALL, pattern_kit
from pack_workshop import surfaces

STEEL, SLATE, GLASS = RAMPS["steel"], RAMPS["slate"], RAMPS["glass"]
VIOLET, GLOW, GOLD, AMBER = RAMPS["violet"], RAMPS["glow"], RAMPS["gold"], RAMPS["amber"]
QUARTZ, CRYSTAL = RAMPS["quartz"], m.ramp("#4b3a94", "#6a55c4", "#8d7ae6", "#b5a6fa", "#e4dcff")
WHITE, BLACK = m.CREAM, m.ramp("#23252c", "#30333b", "#3d414a", "#4c515b", "#646a76")


def wet_sponge(kit=SMALL):
    """The sponge's own stones, soaked: darker, with soft water pools in the pores and crisp glints."""
    img, k = kit.cobbles(m.ramp("#3f3a1c", "#5e5222", "#766628", "#8d7c32", "#a69544"), 425), kit.size // 16

    def dot(x, y, size, color):
        img.paste((*color, 255), (x * k, y * k, x * k + size, y * k + size))
    for x, y in ((2, 3), (3, 3), (2, 4), (10, 2), (11, 2), (7, 8), (8, 8), (7, 9), (8, 9), (13, 11), (3, 12), (4, 12), (11, 14)):
        dot(x, y, k, (44, 92, 144))
    for x, y in ((3, 4), (11, 3), (8, 9), (4, 12)):
        dot(x, y, k, (32, 68, 112))
    for x, y in ((2, 3), (10, 2), (7, 8), (3, 12)):
        dot(x, y, max(1, k // 2), (168, 222, 248))
    return img


def _cubes(kit=SMALL):
    """One tile on all six faces."""
    slate, vault, star = kit.ashlar(m.ARCANE, 401), kit.bricks(m.VAULT, 403), kit.bricks(m.STAR, 405)
    ceiling, floor = kit.ashlar(m.VAULT, 407), kit.tiles(m.VAULT, 409)
    return {
        "polished_stone": kit.smooth(m.CONCRETE, 491), "polished_limestone": kit.smooth(m.CREAM, 492),
        "lime_plaster_wall": kit.smooth(WHITE, 493), "lime_floor_tile": kit.tiles(WHITE, 494, 8),
        "mortar_brick_wall": kit.bricks(m.BRICK, 495), "mortar_cobble_wall": kit.cobbles(m.CONCRETE, 496),
        "glazed_brick_wall": kit.tiles(m.GLAZE, 497, 8),
        "brick": kit.bricks(m.BRICK, 411), "marble": kit.veined(m.MARBLE, 413), "concrete": kit.smooth(m.CONCRETE, 415),
        "ceramic_tile": kit.tiles(m.GLAZE, 417), "tile_ceramic": kit.tiles(m.CREAM, 419), "metal_block": kit.plate([*STEEL[1:], RAMPS["pearl"][3]], 421),
        "kitchen_floor": kit.tiles(WHITE, 423, 8, BLACK), "sponge": kit.cobbles(m.SPONGE, 425),
        "wet_sponge": wet_sponge(kit),
        "floor_grate": kit.grate(STEEL, 427), "dam_wall_block": kit.ashlar(m.CONCRETE, 429),
        "vault_wall": vault, "vault_wall_cracked": kit.cracked(vault, m.VAULT, 431),
        "vault_floor": floor, "vault_floor_cracked": kit.cracked(floor, m.VAULT, 433),
        "vault_ceiling": ceiling, "vault_ceiling_cracked": kit.cracked(ceiling, m.VAULT, 435),
        "deco_stone_brick": kit.bricks(m.ARCANE, 437), "deco_wall": slate, "deco_floor": kit.tiles(m.ARCANE, 439),
        "deco_glyph_floor": kit.glyph(kit.tiles(m.ARCANE, 439, 16), VIOLET),
        "deco_aged_brick": kit.bricks(m.AGED, 441), "deco_aged_cobble": kit.cobbles(m.AGED, 443),
        "deco_quartz_block": kit.veined(QUARTZ, 445), "deco_quartz_chiseled": kit.chiseled(QUARTZ, 447),
        "deco_crystal_block": kit.veined(CRYSTAL, 449), "deco_glow_stone": kit.cobbles(AMBER, 451),
        "deco_lamp": kit.lamp(m.ARCANE, 453, AMBER), "deco_crystal_lamp": kit.lamp(m.ARCANE, 455, VIOLET, 0.52),
        "deco_star_ceramic_block": kit.smooth(m.STAR, 457), "deco_star_ceramic_brick": star,
        "deco_star_ceramic_cracked": kit.cracked(star, m.STAR, 459), "deco_star_ceramic_overgrown": kit.overgrown(star, 461),
        "deco_star_ceramic_chiseled": kit.chiseled(m.STAR, 463, GOLD), "deco_star_lamp": kit.lamp(m.STAR, 465, GOLD),
        "deco_resolver_ring_lamp": kit.lamp(STEEL, 467, GLOW, 0.42),
        "deco_stellar_alloy_block": kit.plate(m.STELLAR, 469), "deco_stellar_alloy_grate": kit.grate(m.STELLAR, 471),
        "deco_catalyst_alloy_block": kit.plate(m.CATALYST, 473), "deco_catalyst_alloy_grate": kit.grate(m.CATALYST, 475),
        "deco_primal_alloy_block": kit.plate(m.PRIMAL, 477), "deco_primal_alloy_grate": kit.grate(m.PRIMAL, 479),
        "harmony_alloy_block": kit.plate(m.HARMONY, 481), "deco_dense_atlas_wall": kit.chiseled(m.VOID, 483, GLOW),
        "harmony_wood_planks": kit.boards(m.HARMONY, 485), "planks_resin": kit.boards(m.RESIN, 487),
        "industrial_lamp": kit.lamp(STEEL, 489, AMBER),
    }


def _panes(kit=SMALL):
    """Glass: drawn in the see-through pass, where panes of one kind join without inner faces."""
    out = {f"reinforced_glass_t{t}": kit.glass(GLASS, 0, edge) for t, edge in
           enumerate((STEEL, RAMPS["copper"], GOLD, VIOLET), 1)}
    out.update({"glass_pigmented": kit.glass(RAMPS["crystal"], 0), "deco_glass": kit.glass(VIOLET, 0, m.ARCANE),
                "deco_void_glass_block": kit.glass(VIOLET, 0, m.VOID)})
    return out


# Display colour of white light after one block of glass; no "cloudy", so nothing is scattered on the way.
CLEAR = "#eaf6f2"
STAINED = {"glass_pigmented": "#ef8496", "deco_glass": "#c9b2f2", "deco_void_glass_block": "#7a62c8"}


# Upright blocks: (side tile, end tile).
def _columns(kit=SMALL):
    def shaft(r, seed):
        return kit.pillar(r, seed), kit.chiseled(r, seed + 1)
    return {
        "deco_pillar": shaft(m.ARCANE, 501), "deco_quartz_pillar": shaft(QUARTZ, 503),
        "deco_star_ceramic_pillar": shaft(m.STAR, 505), "deco_primal_alloy_pillar": shaft(m.PRIMAL, 507),
        "deco_vault_pillar": shaft(m.VAULT, 509), "deco_resolver_pillar": shaft(STEEL, 511),
        "harmony_wood_log": (kit.bark(m.HARMONY, 513), kit.cut_end(m.HARMONY, m.CREAM, 515)),
    }


# Partial shapes borrow the tile of a full block: (tile, boxes).
SLAB = [([0, 0, 0], [16, 8, 16])]
STEPS = SLAB + [([0, 8, 8], [16, 16, 16])]
SHAPES = {"deco_slab": ("deco_stone_brick", SLAB), "deco_stairs": ("deco_stone_brick", STEPS),
          "deco_crystal_slab": ("deco_crystal_block", SLAB), "deco_aged_slab": ("deco_aged_brick", SLAB)}


def concrete_colors():
    theme = Path(__file__).resolve().parents[1] / "crates/mw-sandbox/data/themes/concrete.json"
    return {item["key"]: item["color"] for item in json.loads(theme.read_text(encoding="utf-8"))["items"]}


def concrete_tiles(size):
    kit = pattern_kit(size)
    tiles = {}
    for name, rgb in concrete_colors().items():
        channels = [(rgb >> shift) & 255 for shift in (16, 8, 0)]
        ramp = [
            tuple(min(255, round(channel * scale + lift)) for channel in channels) + (255,)
            for scale, lift in ((0.55, 0), (0.78, 0), (1.0, 0), (1.0, 21), (1.0, 46))
        ]
        if name.startswith("concrete_powder_"):
            powder = Image.new("RGBA", (size, size))
            powder.putdata([
                blend(ramp, m.grain(x * 16 // size, y * 16 // size, 701, 0.65, 0.44, 0.24)
                      + (h(x, y, 719) - 0.5) * 0.16)
                for y in range(size) for x in range(size)
            ])
            tiles[name] = powder
        else:
            tiles[name] = kit.smooth(ramp, 713)
    return tiles


def building_tiles(size=16):
    kit = pattern_kit(size)
    out = {**_cubes(kit), **_panes(kit), **surfaces(size), **concrete_tiles(size)}
    for name, (side, end) in _columns(kit).items():
        out[name + "_side"], out[name + "_end"] = side, end
    return out


# Survival base shapes; their geometry comes from the game, so only the tiles are named here.
BASE_SHAPES = {"plank": "planks", "cobble": "rubble", "stone": "stone"}
CLOTH = (
    "white", "black", "red", "orange", "yellow", "green", "blue", "purple",
    "light_gray", "gray", "brown", "lime", "cyan", "light_blue", "magenta", "pink",
)
EXTRA_BANNERS = ("light_gray", "gray", "brown", "lime", "cyan", "light_blue", "magenta", "pink")


def _base_blocks():
    out = {f"{m}_{s}": {"model": "faces", "faces": {"all": t}} for m, t in BASE_SHAPES.items() for s in ("slab", "stairs")}
    out.update({f"cloth_{c}": {"model": "faces", "faces": {"all": "cloth_" + c}, "soaks": "cloth"} for c in CLOTH})
    out.update({f"banner_{c}": {"model": "faces", "faces": {"all": "cloth_" + c}, "soaks": "cloth"} for c in EXTRA_BANNERS})
    out["ladder_wood"] = {"model": "faces", "faces": {"all": "ladder_rail"}}
    out.update({name: {"model": "faces", "faces": {"all": name}} for name in concrete_colors()})
    out.update(lantern_blocks())
    return out


def building_blocks():
    b = {name: {"model": "faces", "faces": {"all": name}} for name in _cubes()}
    b.update({name: {"model": "faces", "render": "translucent", "faces": {"all": name},
                     "inside": {"tint": STAINED.get(name, CLEAR)}} | ({"joins": "line"} if name in STAINED else {})
              for name in _panes()})
    for name in _columns():
        b[name] = {"model": "faces", "faces": {"side": name + "_side", "up": name + "_end", "down": name + "_end"}}
    b.update(_base_blocks())
    for name, (look, boxes) in SHAPES.items():
        b[name] = {"feature": "factory", "model": "faces", "faces": {"all": look}, "parts": {"boxes": [
            {"from": lo, "to": hi, "faces": {"all": look}} for lo, hi in boxes]}}
    return b
