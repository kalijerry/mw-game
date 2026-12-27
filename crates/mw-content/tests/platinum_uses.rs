//! 六种铂族金属和稀土磁钢各有一处非它不可的去处。

#[test]
fn every_rare_metal_has_a_machine_that_cannot_be_built_without_it() {
    let (items, recipes) = mw_content::default_items().unwrap();
    for (machine, part) in [
        ("pcb_mounter_t5", "powder_palladium"),
        ("car_engine_line_t4", "powder_rhodium"),
        ("crystal_puller_t5", "powder_iridium"),
        ("wafer_stepper_t5", "powder_ruthenium"),
        ("wafer_saw_t6", "powder_osmium"),
        ("stacker_crane_t4", "motor_rare_earth"),
        ("stacker_crane_t4", "magnetic_bearing"),
    ] {
        let made = items.id(machine).unwrap_or_else(|| panic!("缺 {machine}"));
        let part_id = items.id(part).unwrap_or_else(|| panic!("缺 {part}"));
        let makers = recipes.makers(made);
        assert!(!makers.is_empty(), "{machine} 没有配方");
        for r in makers {
            let uses = r.ingredients().iter().any(|s| s.item == part_id);
            assert!(uses, "{machine} 的配方 {} 不用 {part}", r.id);
        }
    }
}
