"""名单：第三、四批外来图标里每个名字用哪种画法。名字写全，不靠剪影猜。"""
from pack_icons32_crystals import orb
from pack_icons32_devices import device
from pack_icons32_matter import chunk, cluster, dish, gem, ring
from pack_icons32_raw import boat, circuit, linkage, lump, ore, pellets, shears, stick
from pack_icons32_stock import fines, gear, ingot, plate, powder, rod, tube

_METAL = ("catalyst_alloy", "primal_alloy", "stellar_alloy")
_BY_FORM = {
    ingot: [f"{m}_ingot" for m in (*_METAL, "decay_steel", "dense_lattice")]
    + [f"mat_{n}" for n in ("iridium", "silver", "thruster_alloy", "titanium", "tungsten")],
    plate: ["catalyst_alloy_plate", "dense_lattice_plate", "mat_shield_lead_alloy", "primal_alloy_plate",
            "stellar_alloy_plate"],
    gear: [f"{m}_gear" for m in _METAL],
    rod: [f"{m}_rod" for m in _METAL],
    tube: [f"{m}_tube" for m in _METAL],
    powder: [f"{m}_dust" for m in _METAL] + ["dye_black", "dye_white"],
    fines: [f"{m}_tiny_dust" for m in _METAL],
    gem: ["catalyst", "mat_red_crystal", "mat_reef_crystal", *(f"mat_realm_{i}" for i in range(1, 7))],
    chunk: ["glass_batch", "glass_gob", "mat_backfill_binder", "mat_insulating_foam", "mat_reef_slag", "mat_resin",
            *(f"mat_clump_{x}" for x in "abcd"), *(f"ore_chunk_clump_{x}" for x in "abcd"),
            *(f"ore_chunk_{n}" for n in ("coal", "copper", "gold", "iridium", "iron", "lead", "nickel", "reef_slag",
                                         "silver", "sulfur", "tin", "titanium", "tungsten", "zinc")),
            *(f"ore_chunk_realm_{i}" for i in range(1, 7))],
    cluster: ["ore_chunk_quartz", "ore_chunk_reef_crystal",
              *(f"ore_cluster_{n}" for n in ("copper", "zinc", "gold", "nickel", "iron", "lead", "silver", "tin"))],
    dish: [f"strain_{n}" for n in ("acetic", "cellulose", "culture", "enzyme", "fixer", "lactic", "leach",
                                   "template", "yeast")],
    ring: ["mat_seal_gasket", "part_seal_ring"],
    orb: ["decay_pellet", "decay_pellet_spent", "stellar_particle",
          *(f"catalyst_precursor_t{i}" for i in range(4, 8))],
}

_BY_FORM[powder] += [f"powder_{n}" for n in ("clay", "coal", "stone", "sulfur")]
_BY_FORM[cluster] += ["quartz"]
_BY_FORM[chunk] += ["sulfur"]
_BY_FORM[lump] = ["coal", "charcoal"]
_BY_FORM[ore] = [*(f"{n}_ore" for n in ("copper", "iron", "nickel", "tin", "zinc")), "ore_sulfur", "ore_tungsten"]
_BY_FORM[pellets] = [f"powder_{n}" for n in ("carbon", "glass", "plastic", "resin", "rubber", "silicon")] + [
    f"fines_{n}" for n in ("plastic", "resin", "rubber")]
for _form, _name in ((circuit, "circuit"), (boat, "boat"), (shears, "shears"), (stick, "stick"), (linkage, "linkage")):
    _BY_FORM[_form] = [_name]

NAMED = {name: form for form, names in _BY_FORM.items() for name in names}

# 这两批里剩下的都是带外壳的器件，按自己的剪影重新倒角。
CASED_LISTS = ("pack_handdrawn_items_3308.txt", "pack_handdrawn_items_3357.txt")


def cased():
    from pathlib import Path
    return {name: device for file in CASED_LISTS
            for name in Path(__file__).with_name(file).read_text("utf-8").split()}
