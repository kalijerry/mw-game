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
    for key in mw_content::retired_keys() {
        if let Some(id) = items.id(&key) {
            assert_ne!(items.get(id).key, key);
        }
    }
}
