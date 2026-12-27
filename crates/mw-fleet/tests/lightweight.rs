//! 轻蒙皮：比钢铁方块轻，各自记下省了多少。
use mw_fleet::Catalog;
use mw_world::{BlockDef, BlockRegistry, Registry};

#[test]
fn hull_blocks_are_light_and_record_what_they_save() {
    let mut r = Registry::new();
    for name in [
        "base:iron_block",
        "base:vehicle_hull_aluminum",
        "base:vehicle_hull_titanium",
        "base:vehicle_hull_composite",
    ] {
        r.register(BlockDef::solid(name, 1)).unwrap();
    }
    let cat = Catalog::read(&r, r.len(), |_| false);
    let cell = |name: &str| cat.cell(r.lookup(name).unwrap()).unwrap();
    let iron = cell("base:iron_block");
    let [al, ti, comp] = ["aluminum", "titanium", "composite"]
        .map(|m| cell(&format!("base:vehicle_hull_{m}")));
    assert_eq!(iron.saved, 0.0);
    assert!(comp.mass < al.mass && al.mass < ti.mass && ti.mass < iron.mass);
    assert!(al.toughness < ti.toughness);
    for c in [al, ti, comp] {
        assert!((c.mass + c.saved - mw_vehicle::STEEL_MASS).abs() < 1e-6);
    }
}
