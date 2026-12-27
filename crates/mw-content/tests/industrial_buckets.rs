//! 从世界原料制桶、取液，核对实际控制器的灌装与卸料配方。
use mw_content::survival::{reachable, RAW};
use mw_content::{default_items, Content};
use mw_world::{BlockRegistry, Registry};

#[test]
fn industrial_buckets_round_trip_one_litre() {
    let (items, recipes) = default_items().unwrap();
    let have = reachable(&items, &recipes, |_| true).unwrap();
    let mut reg = Registry::new();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let chem = Content::load_shell_chem(&items, &recipes, &reg).unwrap();
    let block = reg.lookup("base:chem_controller_t2").unwrap();
    let empty = [(items.id("bucket").unwrap().0, 1)];
    for fluid in ["hydrogen", "oxygen", "crude_oil"] {
        let key = format!("bucket_{fluid}");
        assert!(have.contains(&key), "从 {RAW} 做不出 {key}");
        let full = [(items.id(&key).unwrap().0, 1)];
        let litre = [(chem.fluid_id(fluid).unwrap(), 1000)];
        let list = chem.recipes_for(block);
        assert!(list.iter().any(|r| {
            r.inputs == empty
                && r.outputs == full
                && r.fluids.inputs == litre
                && r.fluids.outputs.is_empty()
        }));
        assert!(list.iter().any(|r| {
            r.inputs == full
                && r.outputs == empty
                && r.fluids.outputs == litre
                && r.fluids.inputs.is_empty()
        }));
    }
}

#[test]
fn old_parts_resolve_without_adding_catalog_entries() {
    let (items, _) = default_items().unwrap();
    for tier in 1..=7 {
        for (old, new) in [("machine_hull", "casing"), ("drive_unit", "drive")] {
            let id = items.id(&format!("{old}_t{tier}")).unwrap();
            assert_eq!(items.get(id).key, format!("{new}_t{tier}"));
        }
    }
    assert_eq!(items.id("ore_clay"), items.id("clay"));
    let removed = "file prospector_t1 prospector_t2 prospector_t3 control_board_t0 \
                   machine_hull_t0 drive_unit_t0 blueprint_blank blueprint_smelter \
                   blueprint_forming blueprint_foundry blueprint_ore_complex blueprint_chem \
                   blueprint_tower blueprint_assembly_line blueprint_server_room blueprint_culture \
                   blueprint_compartment_tank blueprint_beam";
    for key in removed.split_whitespace() {
        assert!(items.id(key).is_none(), "{key} 仍在物品表里");
    }
}
