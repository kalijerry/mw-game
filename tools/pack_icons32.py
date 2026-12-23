"""32 像素下手工重画的图标。按轮廓认形状：和代表图标同一个剪影的 16 像素原稿都用同一种画法。

64 像素的包把这里的图放大。16 像素的原稿不受影响。"""
from functools import partial

from pack_icons32_crystals import crystal, cube, dust, orb, seed, slab, stairs
from pack_icons32_devices import device
from pack_icons32_gear import (basket, carry_hook, cleaver, hammer, key, knife, locator, mattock, probe_rod, saw,
                               scanner, scoop, shard, sickle, spear, survey_pick, sword, watering_can)
from pack_icons32_gear import wrench as spanner
from pack_icons32_parts import mold, part, pattern
from pack_icons32_stuff import NAMED as MATTER, cased
from pack_icons32_stock import fines, gear, ingot, plate, powder, rod, tube, wire
from pack_icons32_tools import axe, bucket, pickaxe, shovel
from pack_icons32_vault import (cable, cannon, compass, crank, cutter, entropy, painter, pocket, probe, pylon, staff,
                                wrench)

# （名字里的词，代表图标，画法）。名字和剪影都对上才算：电路板和金属板同是方片。
FORMS = (("ingot", "ingot_brass", ingot), ("plate", "plate_brass", plate), ("gear", "gear_brass", gear),
         ("rod", "rod_brass", rod), ("tube", "tube_brass", tube), ("wire", "wire_brass", wire),
         ("powder dust", "powder_brass", powder), ("fines", "fines_brass", fines), ("pick", "iron_pick", pickaxe),
         ("axe", "iron_axe", axe), ("shovel", "iron_shovel", shovel), ("bucket", "bucket", bucket))


# 单件或形状独有的：直接按名字指定。
NAMED = {
    **{f"vault_{m}_slab": slab for m in ("crystal_block", "crystal_chiseled", "crystal_ribbed", "prism_block",
                                         "slate_brick", "slate", "slate_tile")},
    **{f"vault_{m}_stairs": stairs for m in ("crystal_block", "crystal_chiseled", "crystal_ribbed", "prism_block",
                                             "slate_brick", "slate", "slate_tile")},
    "vault_prism_crystal": crystal, "vault_resonite": crystal, "vault_resonite_charged": crystal,
    "vault_prism_seed": seed, "vault_resonite_seed": seed, "vault_resonite_charged_seed": seed,
    "vault_prism_dust": dust, "vault_resonite_dust": dust, "vault_matter_ball": orb, "vault_paint_ball": orb,
    "vault_paint_ball_lit": orb, "vault_tool_wrench": wrench, "vault_tool_staff": staff,
    "vault_tool_cutter": cutter, "vault_tool_cannon": cannon, "vault_tool_painter": painter,
    "vault_tool_compass": compass, "vault_tool_probe": probe, "vault_tool_pocket": pocket,
    "vault_tool_entropy": entropy, "vault_crank": crank, "vault_line_light": cable, "vault_line_trunk": cable,
    "vault_spatial_pylon": pylon,
    **{f"vault_{n}": cube for n in ("assembler", "cell_bench", "charger", "condenser", "crystal_block",
                                    "crystal_chiseled", "crystal_lamp", "crystal_ribbed", "frame", "glass",
                                    "glass_lit", "grinder", "growth_booster", "ore_resonite", "ore_resonite_charged",
                                    "prism_block", "proc_buffer_t1", "proc_buffer_t2", "proc_buffer_t3",
                                    "proc_buffer_t4", "proc_core_t1", "proc_core_t2", "proc_core_t3", "proc_core_t4",
                                    "proc_monitor", "rack", "slate", "slate_brick", "slate_tile", "spatial_io",
                                    "stamper")},
}

_METALS = ("bone", "bronze", "flint", "iron", "nickel_steel", "steel", "titanium", "tungsten", "wood")
_PARTS = ("axe", "binding", "cleaver", "hammer", "handle", "knife", "mattock", "pickaxe", "shovel", "spear", "sword")
for _kind in _PARTS:
    _stem = _kind if _kind in ("binding", "handle") else f"blade_{_kind}"
    NAMED.update({f"{_stem}_{m}": partial(part, _kind) for m in _METALS})
    NAMED.update({f"mold_{_kind}": partial(mold, _kind), f"pattern_{_kind}": partial(pattern, _kind)})
NAMED.update({"blade_composite": partial(part, "knife"), "blade_metal": partial(part, "knife"),
              "blade_wood": partial(part, "knife")})
_TOOLS = {sickle: ("tool_sickle", "tool_sickle_t0", "tool_sickle_t1", "tool_sickle_t2"),
          saw: ("tool_rock_saw_t1", "tool_rock_saw_t2", "tool_rock_saw_t3"), hammer: ("hammer", "tool_hammer"),
          locator: ("tool_hive_locator", "tool_locator"), spanner: ("tool_wrench", "wrench"),
          cleaver: ("tool_cleaver",), knife: ("tool_knife", "tool_grafter", "tool_scraper"), mattock: ("tool_mattock",),
          survey_pick: ("tool_pick_survey",), pickaxe: ("tool_pickaxe",), spear: ("tool_spear", "tool_sampling_needle"),
          sword: ("tool_sword",), scoop: ("tool_hive_scoop",), shovel: ("tool_transplant_spade",),
          carry_hook: ("tool_carry_hook",), watering_can: ("tool_watering_can",), basket: ("tool_basket",),
          probe_rod: ("tool_probe_rod", "tool_probe", "tool_soil_probe"), key: ("tool_label_key",),
          shard: ("tool_shard",), scanner: ("tool_genome_scanner", "tool_config_copy")}
NAMED.update({name: form for form, names in _TOOLS.items() for name in names})

# 带外壳的数字件：和这些代表图标同一剪影的都按外壳画法。
DEVICES = ("vault_cell_shell", "vault_pocket_disk", "vault_card_speed", "vault_port_in", "vault_term",
           "vault_upgrade_t0", "vault_tunnel_item", "vault_bulk_core", "vault_circuit_count", "vault_part_region_1",
           "vault_proc_count", "vault_core_form", "vault_breach_charge", "vault_hub_core", "vault_proc_shell",
           "vault_silicon", "vault_twin_core", "vault_wireless_point", "vault_wireless_rx",
           "vault_part_cell_1", "vault_stamp_count", "vault_panel_lit_bright", "vault_pass_card", "vault_bulk_cell")


def _shape(tile):
    return tile.getchannel("A").point(lambda a: 255 * (a > 0)).tobytes()


def drawn32(originals):
    """`originals`（名字 → 16 像素原稿）里有 32 像素画法的那些。"""
    out = {}
    for words, sample, form in FORMS:
        if sample not in originals:
            continue
        shape = _shape(originals[sample])
        for name, tile in originals.items():
            if set(words.split()) & set(name.split("_")) and _shape(tile) == shape:
                out[name] = form(tile)
    named, fallback = {**NAMED, **MATTER}, cased()
    cases = {_shape(originals[name]) for name in DEVICES if name in originals}
    for name, tile in originals.items():
        if name in named:
            out[name] = named[name](tile)
        elif name not in out and _shape(tile) in cases:
            out[name] = device(tile)
        elif name not in out and name in fallback:
            out[name] = fallback[name](tile)
    return out
