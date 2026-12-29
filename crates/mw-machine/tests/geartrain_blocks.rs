//! 齿轮传动方块登记：21 个方块编号互不冲突，属性为实心、不遮挡、不可右键打开。

use mw_machine::register_machine_blocks;
use mw_world::{BlockRegistry, Registry};
use std::collections::BTreeSet;

const AXIS_PARTS: [&str; 3] = ["gear_shaft", "gear_small", "gear_large"];
const CORNER_PARTS: [&str; 12] = [
    "gear_corner",
    "gear_corner_nx_ny",
    "gear_corner_nx_py",
    "gear_corner_nx_nz",
    "gear_corner_nx_pz",
    "gear_corner_px_ny",
    "gear_corner_px_nz",
    "gear_corner_px_pz",
    "gear_corner_ny_nz",
    "gear_corner_ny_pz",
    "gear_corner_py_nz",
    "gear_corner_py_pz",
];

#[test]
fn geartrain_blocks_are_unique_solid_and_non_opaque() {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    let mut seen = BTreeSet::new();
    for stem in AXIS_PARTS {
        for suffix in ["", ":x", ":z"] {
            let name = format!("base:{stem}{suffix}");
            let id = reg
                .lookup(&name)
                .unwrap_or_else(|| panic!("missing {name}"));
            assert!(seen.insert(id), "duplicate id for {name}");
            assert!(
                reg.is_solid(id) && !reg.is_opaque(id) && !reg.is_usable(id),
                "unexpected flags for {name}"
            );
        }
    }
    for stem in CORNER_PARTS {
        let name = format!("base:{stem}");
        let id = reg
            .lookup(&name)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert!(seen.insert(id), "duplicate id for {name}");
        assert!(
            reg.is_solid(id) && !reg.is_opaque(id) && !reg.is_usable(id),
            "unexpected flags for {name}"
        );
    }
    assert_eq!(seen.len(), 21);
}
