//! 从 `atomic_save` 拆出：`kept_domain_preserves_slot_checksum_and_bytes_untouched`、`legacy_v1_meta_loads_and_upgrades_to_v2_on_save`、`build_meta` 等。

use super::*;

#[test]
fn kept_domain_preserves_slot_checksum_and_bytes_untouched() {
    let mut store = FaultStore::default();
    let mut w = pair_world();
    add(&mut w, "base:a", 1, 0, 5);
    add(&mut w, "base:b", 2, 0, 42);
    w.save(&mut store).unwrap();
    let kept_bytes = store.data["base-b"].clone();

    let mut trimmed = trimmed_world();
    assert_eq!(trimmed.load(&mut store).unwrap().kept_domains, ["base:b"]);

    store.reads.clear();
    store.writes.clear();
    add(&mut trimmed, "base:a", 3, 1, 7);
    trimmed.save(&mut store).unwrap();
    assert_eq!(store.data["base-b"], kept_bytes);
    assert!(!store.reads.iter().any(|k| k == "base-b"));
    assert!(!store.writes.iter().any(|k| k.starts_with("base-b")));

    let mut restored = pair_world();
    restored.load(&mut store).unwrap();
    assert_eq!(restored.snapshot_of::<u64>("base:a"), Some((2, &12)));
    assert_eq!(restored.snapshot_of::<u64>("base:b"), Some((1, &42)));
}

#[test]
fn legacy_v1_meta_loads_and_upgrades_to_v2_on_save() {
    let mut store = FaultStore::default();
    let mut dom_a = Writer::new();
    dom_a.u32(1).bytes(&50u64.to_le_bytes());
    let mut dom_b = Writer::new();
    dom_b.u32(1).bytes(&90u64.to_le_bytes());
    store.data.insert("base-a".into(), dom_a.finish());
    store.data.insert("base-b".into(), dom_b.finish());
    let v1_bytes = legacy_v1_meta(100, &[("base:a", 3, Some(101)), ("base:b", 4, Some(102))]);
    store.data.insert("runtime-meta".into(), v1_bytes);

    let mut trimmed = trimmed_world();
    assert_eq!(trimmed.load(&mut store).unwrap().kept_domains, ["base:b"]);
    assert_eq!(trimmed.snapshot_of::<u64>("base:a"), Some((3, &50)));

    store.writes.clear();
    trimmed.save(&mut store).unwrap();
    assert_eq!(meta_version(&store.data["runtime-meta"]), 3);
    assert_eq!(store.writes, vec!["base-a_alt", "runtime-meta"]);

    let mut full = pair_world();
    full.load(&mut store).unwrap();
    assert_eq!(full.snapshot_of::<u64>("base:a"), Some((3, &50)));
    assert_eq!(full.snapshot_of::<u64>("base:b"), Some((4, &90)));
}

pub(super) fn build_meta(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(2).u64(0).u64(0);
    f(&mut w);
    w.finish()
}

#[test]
fn malformed_meta_guards_against_oom_and_duplicates() {
    let mut w = pair_world();
    let cases = [
        build_meta(|b| {
            b.u32(1).str("block").u32(u32::MAX);
        }),
        build_meta(|b| {
            b.u32(2).str("block").u32(0).str("block").u32(0);
            b.u32(0).u32(0).u32(0);
        }),
        build_meta(|b| {
            b.u32(0).u32(0).u32(2).str("base:a").str("base:a").u32(0);
        }),
        build_meta(|b| {
            b.u32(0).u32(0).u32(0).u32(2);
            for _ in 0..2 {
                b.str("base:a").u64(0).u8(0).u64(0).u8(0).u64(0);
            }
        }),
        build_meta(|b| {
            b.u32(0).u32(0).u32(0).u32(1);
            b.str("base:a").u64(0).u8(0).u64(0).u8(2).u64(0);
        }),
    ];
    for bytes in cases {
        let mut s = FaultStore::default();
        s.data.insert("runtime-meta".into(), bytes);
        assert!(matches!(w.load(&mut s), Err(SaveError::Format(_))));
    }
}
