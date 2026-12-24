//! 从 `edge_cases` 拆出：`corrupt_high_version_byte_is_quarantined_not_too_new`、`backup_retention_sorts_numerically`、`rename_blocks_rejects_duplicate_target_name`。

use super::*;

#[test]
fn corrupt_high_version_byte_is_quarantined_not_too_new() {
    let mut fs = base_fs();
    let file = "state.machines.mws";
    // Corrupt version byte 0xFF with an invalid checksum.
    let corrupt = vec![b'M', b'W', b'S', b'T', 0xFF, 0x00, 0x01, 0x02, 0x03, 0x04];
    fs.files.insert(file.into(), corrupt.clone());

    let targets = targets_v1();
    let abort_opt = Options {
        corrupt: CorruptPolicy::Abort,
        ..Options::default()
    };
    assert!(matches!(
        migrate(&mut fs, &builtin(), &targets, &abort_opt).outcome,
        Outcome::RolledBack(_)
    ));
    assert_eq!(fs.writes(), 0);

    let report = migrate(&mut fs, &builtin(), &targets, &Options::default());
    assert_eq!(report.outcome, Outcome::Migrated);
    assert_eq!(report.quarantined, ["state.machines.mws.corrupt"]);
    assert_eq!(fs.read("state.machines.mws.corrupt").unwrap(), corrupt);
}

#[test]
fn backup_retention_sorts_numerically() {
    let mut fs = base_fs();
    for name in [
        "backup.v2.9999/world.txt",
        "backup.v2.10000/world.txt",
        "backup.v2.10001/world.txt",
        "backup.v2.10002/world.txt",
    ] {
        fs.files.insert(name.into(), TEXT.as_bytes().to_vec());
    }

    let v10_text = "mw-world-save 10\nseed 42\nnames 2\nbase:air\nbase:stone\n";
    fs.files.insert(META.into(), v10_text.as_bytes().to_vec());
    let mut reg = builtin();
    reg.add(Box::new(RenameBlocks {
        from: 10,
        renames: vec![("base:stone".into(), "base:rock".into())],
    }))
    .unwrap();
    let mut targets = targets_v1();
    targets.meta = 11;
    let opts = Options {
        stamp: 1,
        keep_backups: 3,
        ..Options::default()
    };

    let report = migrate(&mut fs, &reg, &targets, &opts);
    assert_eq!(report.outcome, Outcome::Migrated);
    assert_eq!(report.backup.as_deref(), Some("backup.v10.0001"));
    assert_eq!(
        fs.list().unwrap(),
        [
            "backup.v10.0001/world.txt",
            "backup.v2.10001/world.txt",
            "backup.v2.10002/world.txt",
            META,
        ]
    );
}

#[test]
fn rename_blocks_rejects_duplicate_target_name() {
    let mut reg = builtin();
    reg.add(Box::new(RenameBlocks {
        from: 1,
        renames: vec![("base:stone".into(), "base:air".into())],
    }))
    .unwrap();

    let mut fs = base_fs();
    let mut targets = targets_v1();
    targets.meta = 2;
    let report = migrate(&mut fs, &reg, &targets, &Options::default());
    assert!(
        matches!(report.outcome, Outcome::RolledBack(ref msg) if msg.contains("BadOutput")),
        "unexpected outcome: {:?}",
        report.outcome
    );
    assert_eq!(fs.read(META).unwrap(), TEXT.as_bytes());
}
