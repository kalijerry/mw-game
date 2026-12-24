//! 从 `contract` 拆出：`drive`、`determinism_idempotency_and_validation`、`save_restore_roundtrip_and_disable`。

use super::*;

pub(super) fn drive(threads: usize, segmented: bool) -> (u64, VaultSnapshot) {
    let mut set = ModuleSet::new();
    set.add(VaultModule);
    let mut w = set.build(cfg(threads)).unwrap();
    run_seq(
        &mut w,
        &[
            "place 0 0 0 vault_hub_core",
            "place 1 0 0 vault_line_light",
            "place 1 1 0 vault_term",
            "place 2 0 0 vault_rack",
            "disk_add 2 0 0 item 2 3",
            "insert 1 1 1 0 item 42 500",
            "extract 1 1 1 0 item 42 120",
        ],
    );
    if segmented {
        for _ in 0..10 {
            w.step().unwrap();
        }
    } else {
        w.advance(500).unwrap();
    }
    (w.digest(), snap(&w).clone())
}

#[test]
fn determinism_idempotency_and_validation() {
    let (base_d, base_s) = drive(1, false);
    for th in [2, 4, 8] {
        assert_eq!(drive(th, true), (base_d, base_s.clone()));
        assert_eq!(drive(th, false), (base_d, base_s.clone()));
    }

    let mut set = ModuleSet::new();
    set.add(VaultModule);
    let mut w = set.build(cfg(1)).unwrap();
    let r1 = w.submit(cmd(1, 0, "place 0 0 0 vault_hub_core")).unwrap();
    let replay = w.submit(cmd(1, 0, "place 0 0 0 vault_hub_core")).unwrap();
    assert_eq!(r1, replay);
    assert!(w.submit(cmd(1, 0, "place 0 0 0 vault_rack")).is_err());

    let rev = r1.revision;
    assert!(w.submit(cmd(2, rev, "")).is_err());
    assert!(w.submit(cmd(3, rev, "unknown 1")).is_err());
    assert!(w.submit(cmd(4, rev, "place 0 0 0 vault_hub_core")).is_err());
    assert!(w.submit(cmd(5, rev, "disk_add 0 0 0 item 5")).is_err());
    assert!(w.submit(cmd(6, rev, "acl_set 1 2 99")).is_err());
}

#[test]
fn save_restore_roundtrip_and_disable() {
    let mut sys = VaultSystem::empty();
    sys.command(0, b"place 0 0 0 vault_hub_core").unwrap();
    sys.command(0, b"place 1 0 0 vault_line_trunk").unwrap();
    sys.command(0, b"place 1 1 0 vault_term").unwrap();
    sys.command(0, b"place 2 0 0 vault_rack").unwrap();
    sys.command(0, b"disk_add 2 0 0 item 1 2").unwrap();
    sys.command(0, b"acl_set 1 3 7").unwrap();
    sys.command(0, b"insert 3 1 1 0 item 77 250").unwrap();
    let saved = sys.save();

    let mut restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    let q = restored.command(0, b"query 3 1 1 0 item 77").unwrap();
    assert_eq!(u64::from_le_bytes(q.try_into().unwrap()), 250);
    assert!(sys.restore(2, &saved).is_err());
    assert!(sys.restore(1, &[0xFF, 0x01]).is_err());

    let mut trimmed = ModuleSet::new();
    trimmed
        .add(VaultModule)
        .add(ObsMod(VaultObs::default()))
        .disable(VAULT_ID);
    let mut dw = trimmed.build(cfg(1)).unwrap();
    dw.advance(200).unwrap();
    assert!(dw.snapshot::<VaultSnapshot>().is_none());
    assert_eq!(*dw.snapshot::<usize>().unwrap().1, 0);
}
