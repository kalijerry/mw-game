use std::collections::BTreeMap;

use crate::freight::{HOLD_CAPACITY, POD_CAPACITY};
use crate::manifest::{CargoManifest, ManifestError, KNOWN_ORES};

#[test]
fn deterministic_order_and_zero_pruning() {
    let mut a = CargoManifest::new();
    a.load("ore_uranium", 50, POD_CAPACITY).unwrap();
    a.load("ore_tungsten", 120, POD_CAPACITY).unwrap();
    a.load("ore_titanium", 30, POD_CAPACITY).unwrap();
    a.load("ore_platinum", 40, POD_CAPACITY).unwrap();

    let mut b = CargoManifest::new();
    b.load("ore_platinum", 40, POD_CAPACITY).unwrap();
    b.load("ore_titanium", 30, POD_CAPACITY).unwrap();
    b.load("ore_uranium", 50, POD_CAPACITY).unwrap();
    b.load("ore_tungsten", 120, POD_CAPACITY).unwrap();

    assert_eq!(a, b);
    let keys_a: Vec<&str> = a.items().keys().map(String::as_str).collect();
    let keys_b: Vec<&str> = b.items().keys().map(String::as_str).collect();
    assert_eq!(
        keys_a,
        [
            "ore_platinum",
            "ore_titanium",
            "ore_tungsten",
            "ore_uranium"
        ]
    );
    assert_eq!(keys_a, keys_b);
    assert_eq!(a.total(), 240);

    // 卸载归零后键会被移除，不留下零值项。
    assert_eq!(a.unload("ore_titanium", 30), Ok(30));
    assert!(!a.items().contains_key("ore_titanium"));
    assert_eq!(a.get("ore_titanium"), 0);
    assert_eq!(a.total(), 210);
}

#[test]
fn rejects_capacity_overflow_and_invalid_items_without_mutation() {
    let mut m = CargoManifest::new();
    m.load("ore_tungsten", 350, POD_CAPACITY).unwrap();

    assert_eq!(
        m.load("ore_uranium", 51, POD_CAPACITY),
        Err(ManifestError::CapacityExceeded {
            capacity: POD_CAPACITY,
            current: 350,
            attempted: 51,
        })
    );
    // 失败后原货单不受影响。
    assert_eq!(m.total(), 350);
    assert_eq!(m.get("ore_uranium"), 0);

    // 恰好装满允许。
    assert_eq!(m.load("ore_uranium", 50, POD_CAPACITY), Ok(()));
    assert_eq!(m.total(), POD_CAPACITY);
    assert_eq!(m.check_capacity(POD_CAPACITY), Ok(()));
    assert!(m.check_capacity(POD_CAPACITY - 1).is_err());

    // 拒绝 u32 溢出。
    let mut huge = CargoManifest::new();
    huge.load("ore_tungsten", u32::MAX - 5, u32::MAX).unwrap();
    assert!(huge.load("ore_uranium", 10, u32::MAX).is_err());
    assert_eq!(huge.total(), u32::MAX - 5);

    // 拒绝空键与空白键。
    assert!(matches!(
        m.load("", 1, HOLD_CAPACITY),
        Err(ManifestError::InvalidItem { .. })
    ));
    assert!(matches!(
        m.load("   ", 1, HOLD_CAPACITY),
        Err(ManifestError::InvalidItem { .. })
    ));
}

#[test]
fn unload_and_transfer_preserve_conservation() {
    let mut hold = CargoManifest::new();
    hold.load("ore_tungsten", 250, HOLD_CAPACITY).unwrap();
    hold.load("ore_platinum", 150, HOLD_CAPACITY).unwrap();

    let mut pod = CargoManifest::new();
    // 装不下时源货单必须完整回滚。
    assert!(hold
        .transfer_to(&mut pod, "ore_tungsten", 200, 100)
        .is_err());
    assert_eq!(hold.get("ore_tungsten"), 250);
    assert!(pod.is_empty());

    // 正常转移守恒。
    assert_eq!(
        hold.transfer_to(&mut pod, "ore_tungsten", 200, POD_CAPACITY),
        Ok(200)
    );
    assert_eq!(
        hold.transfer_to(&mut pod, "ore_platinum", 150, POD_CAPACITY),
        Ok(150)
    );
    assert_eq!(hold.total(), 50);
    assert_eq!(pod.total(), 350);
    assert_eq!(hold.total() + pod.total(), 400);

    // 超额卸载被拒绝且状态不变。
    assert_eq!(
        hold.unload("ore_tungsten", 51),
        Err(ManifestError::InsufficientItem {
            item: "ore_tungsten".into(),
            available: 50,
            requested: 51,
        })
    );
    assert_eq!(hold.unload_all("ore_tungsten"), 50);
    assert!(hold.is_empty());
}

#[test]
fn known_ores_and_from_entries_ignore_zero_amounts() {
    for ore in KNOWN_ORES {
        assert!(CargoManifest::is_known_ore(ore));
        assert!(CargoManifest::is_known_ore(&format!("base:{ore}")));
    }
    assert!(!CargoManifest::is_known_ore("coal"));

    let mut entries = BTreeMap::new();
    entries.insert("ore_tungsten".into(), 10);
    entries.insert("ore_titanium".into(), 0);
    let m = CargoManifest::from_entries(entries, POD_CAPACITY).unwrap();
    assert_eq!(m.items().len(), 1);
    assert_eq!(m.verify_total(10), Ok(()));
    assert_eq!(
        m.verify_total(11),
        Err(ManifestError::TotalMismatch {
            expected: 11,
            actual: 10
        })
    );
}
