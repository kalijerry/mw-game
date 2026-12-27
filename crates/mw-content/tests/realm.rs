//! 从六种矿厅原料开始，实际走工作台匹配和扣料。
use mw_items::{Grid, ItemStack};

#[test]
fn chart_six_materials_memorials_and_relinker_are_craftable() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let one = |k: &str| ItemStack::new(items.id(k).unwrap_or_else(|| panic!("{k}")), 1);
    let make = |key: &str, parts: &[ItemStack]| {
        let mut grid = Grid::new(3, 3);
        for (i, s) in parts.iter().enumerate() {
            grid.cells.set(i, Some(*s));
        }
        let result = grid.craft_once(&items, &recipes);
        assert_eq!(result, Some(one(key)), "{key}");
        result.unwrap()
    };
    let steel = one("plate_steel");
    let wire = one("wire");
    let quartz = one("quartz");
    let glass = one("glass");
    let lattice = || make("mat_gate_lattice", &[steel, wire, quartz, wire, steel]);
    let dial = || {
        let core = make("gate_core_crystal", &[lattice(), glass, quartz]);
        make("gate_dial_crystal", &[core, one("circuit"), wire])
    };
    let card = make("gate_address_card", &[dial(), one("gate_address_book")]);
    make("realm_map", &[card, one("cloth"), quartz]);
    let mut alloys = Vec::new();
    for n in 1..=6 {
        let stone = one(&format!("realm_ground_{n}"));
        let cluster = one(&format!("specialty_realm_{n}"));
        let bud = make(&format!("harvest_realm_{n}"), &[cluster, glass]);
        let ore = make(
            &format!("ore_chunk_realm_{n}"),
            &[stone, stone, one("cobble")],
        );
        let essence = make(&format!("refined_specialty_{n}"), &[ore, bud, one("coal")]);
        let alloy = make(&format!("mat_realm_{n}"), &[essence, one("iron_ingot")]);
        make(&format!("realm_trophy_{n}"), &[alloy, stone, glass]);
        alloys.push(alloy);
    }
    let base = make(
        "gate_base_camo",
        &[alloys[0], alloys[1], alloys[2], lattice()],
    );
    make(
        "plot_door_relink",
        &[alloys[3], alloys[4], alloys[5], base, dial()],
    );
}
