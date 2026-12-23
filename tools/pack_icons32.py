"""32 像素下手工重画的图标。按轮廓认形状：和代表图标同一个剪影的 16 像素原稿都用同一种画法。

64 像素的包把这里的图放大。16 像素的原稿不受影响。"""
from pack_icons32_crystals import crystal, cube, dust, orb, seed, slab, stairs
from pack_icons32_devices import device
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
    cases = {_shape(originals[name]) for name in DEVICES if name in originals}
    for name, tile in originals.items():
        if name in NAMED:
            out[name] = NAMED[name](tile)
        elif name not in out and _shape(tile) in cases:
            out[name] = device(tile)
    return out
