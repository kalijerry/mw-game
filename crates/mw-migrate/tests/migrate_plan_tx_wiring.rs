//! 迁移计划、注册表、事务、日志恢复、内存后端与编解码接线集成测试。

use mw_coord::{put_fixed, Coord, WORLD_LIMIT};
use mw_migrate::{
    builtin, migrate, probe, recover, Context, CorruptPolicy, MemFs, MigrateError, Migration,
    Options, Outcome, Payload, Registry, RenameBlocks, SaveFs, Scope, Targets,
};
use std::collections::BTreeMap;

const META_FILE: &str = "world.txt";
const META_V1: &str = "mw-world-save 1\nseed 7\nnames 2\nbase:air\nbase:stone\n";

fn seal(mut b: Vec<u8>) -> Vec<u8> {
    let h = b.iter().fold(0x811c_9dc5u32, |h, x| {
        (h ^ u32::from(*x)).wrapping_mul(0x0100_0193)
    });
    b.extend(h.to_le_bytes());
    b
}
fn enc_rmeta(ver: u32, payload: &[u8]) -> Vec<u8> {
    seal([b"MWST".as_slice(), &ver.to_le_bytes(), payload].concat())
}
fn enc_rdom(ver: u32, payload: &[u8]) -> Vec<u8> {
    let len = (payload.len() as u32).to_le_bytes();
    seal([b"MWST".as_slice(), &ver.to_le_bytes(), &len, payload].concat())
}
fn enc_region(ver: u32, entries: &[([Coord; 3], &[u8])]) -> Vec<u8> {
    let mut b = [
        b"MWRG".as_slice(),
        &ver.to_le_bytes(),
        &(entries.len() as u32).to_le_bytes(),
    ]
    .concat();
    for (pos, data) in entries {
        put_fixed(&mut b, *pos);
        b.extend((data.len() as u32).to_le_bytes());
        b.extend(*data);
    }
    seal(b)
}
struct StateTag(Scope, u32, u8);
impl Migration for StateTag {
    fn scope(&self) -> Scope {
        self.0.clone()
    }
    fn from(&self) -> u32 {
        self.1
    }
    fn apply(&self, input: Payload, _: &Context) -> Result<Payload, MigrateError> {
        let Payload::State(mut d) = input else {
            return Err(MigrateError::BadOutput);
        };
        d.push(self.2);
        Ok(Payload::State(d))
    }
}
struct RegionTag(u32, u8, Vec<[Coord; 3]>);
impl Migration for RegionTag {
    fn scope(&self) -> Scope {
        Scope::Region
    }
    fn from(&self) -> u32 {
        self.0
    }
    fn apply(&self, input: Payload, _: &Context) -> Result<Payload, MigrateError> {
        let Payload::Region(mut es) = input else {
            return Err(MigrateError::BadOutput);
        };
        assert_eq!(es.iter().map(|e| e.pos).collect::<Vec<_>>(), self.2);
        es.iter_mut().for_each(|e| e.data.push(self.1));
        Ok(Payload::Region(es))
    }
}
fn meta_step(from: u32, old: &str, new: &str) -> Box<dyn Migration> {
    Box::new(RenameBlocks {
        from,
        renames: vec![(old.into(), new.into())],
    })
}
fn tgts(meta: u32, region: u32, states: &[(&str, u32)]) -> Targets {
    let states = states.iter().map(|(k, v)| ((*k).into(), *v)).collect();
    Targets {
        meta,
        region,
        states,
    }
}

#[test]
fn registry_bounds_and_out_of_order_multi_scope_plan_installs_meta_last() {
    let mut reg = Registry::new();
    let max = meta_step(u32::MAX, "base:a", "base:b");
    assert!(matches!(reg.add(max), Err(MigrateError::BadOutput)));
    let back = reg.plan(&Scope::Meta, 3, 2);
    assert!(matches!(back, Err(MigrateError::NoPath { at: 3, .. })));
    assert!(reg.plan(&Scope::Meta, 2, 2).unwrap().is_empty());

    // 乱序注册，并用冒号域名验证与连字符文件名及 _alt 槽位的归一化匹配。
    let sample = Scope::State("base:sample".into());
    reg.add(meta_step(2, "base:rock", "base:basalt")).unwrap();
    reg.add(meta_step(1, "base:stone", "base:rock")).unwrap();
    reg.add(Box::new(StateTag(sample.clone(), 2, 0x22)))
        .unwrap();
    reg.add(Box::new(StateTag(sample, 1, 0x11))).unwrap();
    let rm = Scope::State("runtime-meta".into());
    reg.add(Box::new(StateTag(rm, 1, 0x99))).unwrap();
    let pos = mw_coord::coord3([1, 2, 3]);
    reg.add(Box::new(RegionTag(1, 0x77, vec![pos]))).unwrap();

    let mut fs = MemFs::from_files(BTreeMap::from([
        (META_FILE.into(), META_V1.as_bytes().to_vec()),
        ("r.0.0.0.mwr".into(), enc_region(1, &[(pos, b"r")])),
        ("state.base-sample.mws".into(), enc_rdom(1, b"m")),
        ("state.base-sample_alt.mws".into(), enc_rdom(1, b"a")),
        ("state.runtime-meta.mws".into(), enc_rmeta(1, b"rm")),
    ]));
    let t = tgts(3, 2, &[("base:sample", 3), ("runtime-meta", 2)]);
    let rep = migrate(&mut fs, &reg, &t, &Options::default());
    assert_eq!(rep.outcome, Outcome::Migrated);
    assert_eq!(rep.migrated.last().map(String::as_str), Some(META_FILE));
    assert_eq!(rep.steps_applied, 8);
    assert_eq!(
        fs.read("state.base-sample.mws").unwrap(),
        enc_rdom(3, &[b'm', 0x11, 0x22])
    );
    assert_eq!(
        fs.read("state.base-sample_alt.mws").unwrap(),
        enc_rdom(3, &[b'a', 0x11, 0x22])
    );
    assert_eq!(
        fs.read("state.runtime-meta.mws").unwrap(),
        enc_rmeta(2, &[b'r', b'm', 0x99])
    );
    assert!(probe(&fs, &t).unwrap().files.iter().all(|f| f.checksum_ok));
    let meta_out = String::from_utf8(fs.read(META_FILE).unwrap()).unwrap();
    assert!(meta_out.contains("base:basalt"));
}

#[test]
fn region_far_coord_64bit_roundtrip_and_duplicate_coord_quarantined() {
    let far = [WORLD_LIMIT, -WORLD_LIMIT, i64::MAX];
    let min = [i64::MIN, WORLD_LIMIT - 1, -(WORLD_LIMIT - 1)];
    let mut fs = MemFs::from_files(BTreeMap::from([
        (META_FILE.into(), META_V1.as_bytes().to_vec()),
        (
            "r.0.0.0.mwr".into(),
            enc_region(1, &[(far, b"ok"), (min, b"lo")]),
        ),
        (
            "r.1.0.0.mwr".into(),
            enc_region(1, &[(far, b"a"), (far, b"b")]),
        ),
    ]));
    let mut reg = builtin();
    reg.add(Box::new(RegionTag(1, 0xAB, vec![far, min])))
        .unwrap();
    let t = tgts(1, 2, &[]);
    let p = probe(&fs, &t).unwrap();
    assert!(
        !p.files
            .iter()
            .find(|f| f.name == "r.1.0.0.mwr")
            .unwrap()
            .checksum_ok
    );

    let rep = migrate(&mut fs, &reg, &t, &Options::default());
    assert_eq!(rep.outcome, Outcome::Migrated);
    assert_eq!(rep.quarantined, ["r.1.0.0.mwr.corrupt"]);
    assert_eq!(rep.migrated, ["r.0.0.0.mwr"]);
    let exp = enc_region(2, &[(far, &[b'o', b'k', 0xAB]), (min, &[b'l', b'o', 0xAB])]);
    assert_eq!(fs.read("r.0.0.0.mwr").unwrap(), exp);
}

#[test]
fn runtime_domain_malformed_framing_is_rejected_and_quarantined() {
    let raw =
        |len: u32, d: &[u8]| seal([b"MWST", &1u32.to_le_bytes(), &len.to_le_bytes(), d].concat());
    let mut fs = MemFs::from_files(BTreeMap::from([
        (META_FILE.into(), META_V1.as_bytes().to_vec()),
        ("state.base-alpha.mws".into(), raw(9, b"abc")),
        ("state.base-beta.mws".into(), raw(2, b"ok!")),
    ]));
    let mut reg = builtin();
    reg.add(meta_step(1, "base:stone", "base:rock")).unwrap();
    let t = tgts(2, 1, &[]);
    let abort = Options {
        corrupt: CorruptPolicy::Abort,
        ..Options::default()
    };
    assert!(matches!(
        migrate(&mut fs, &reg, &t, &abort).outcome,
        Outcome::RolledBack(_)
    ));
    assert_eq!(fs.writes(), 0);
    let rep = migrate(&mut fs, &reg, &t, &Options::default());
    assert_eq!(rep.outcome, Outcome::Migrated);
    assert_eq!(
        rep.quarantined,
        [
            "state.base-alpha.mws.corrupt",
            "state.base-beta.mws.corrupt"
        ]
    );
    assert_eq!(rep.migrated, [META_FILE]);
}

#[test]
fn journal_prepare_and_begin_with_corrupt_dest_recovery() {
    let mut prep = MemFs::from_files(BTreeMap::from([
        (META_FILE.into(), META_V1.as_bytes().to_vec()),
        ("backup.v1.0007/world.txt".into(), b"partial".to_vec()),
        (
            "migrate.journal".into(),
            b"backup.v1.0007\nworld.txt\nprepare\n".to_vec(),
        ),
    ]));
    assert!(recover(&mut prep).unwrap());
    assert_eq!(prep.read(META_FILE).unwrap(), META_V1.as_bytes());
    assert!(
        prep.read("backup.v1.0007/world.txt").is_err() && prep.read("migrate.journal").is_err()
    );
    let writes = prep.writes();
    assert!(!recover(&mut prep).unwrap());
    assert_eq!(prep.writes(), writes);

    let orig = enc_rmeta(1, b"orig");
    let mut begin = MemFs::from_files(BTreeMap::from([
        (META_FILE.into(), b"mw-world-save 2\n".to_vec()),
        ("state.runtime-meta.mws.corrupt".into(), orig.clone()),
        ("backup.v1.0008/world.txt".into(), META_V1.as_bytes().to_vec()),
        ("backup.v1.0008/state.runtime-meta.mws".into(), orig.clone()),
        (
            "migrate.journal".into(),
            b"backup.v1.0008\nstate.runtime-meta.mws\nstate.runtime-meta.mws.corrupt\nworld.txt\nbegin\n".to_vec(),
        ),
    ]));
    assert!(recover(&mut begin).unwrap());
    assert_eq!(begin.read(META_FILE).unwrap(), META_V1.as_bytes());
    assert_eq!(begin.read("state.runtime-meta.mws").unwrap(), orig);
    assert!(begin.read("state.runtime-meta.mws.corrupt").is_err());

    for bad in [
        b"backup.v1.0009\nstate.machines.mws.corrupt\nbegin\n".as_slice(),
        b"backup.v1.0009\nworld.txt\nunknown\n".as_slice(),
        b"backup.v1.0009\n".as_slice(),
    ] {
        let mut inv = MemFs::from_files(BTreeMap::from([
            (META_FILE.into(), META_V1.as_bytes().to_vec()),
            ("migrate.journal".into(), bad.to_vec()),
        ]));
        let err = recover(&mut inv);
        assert!(matches!(err, Err(MigrateError::InvalidJournal)));
        assert_eq!(inv.writes(), 0);
        let r = migrate(&mut inv, &builtin(), &tgts(1, 1, &[]), &Options::default());
        assert!(r.recovery_required && matches!(r.outcome, Outcome::RolledBack(_)));
    }
}

#[test]
fn deterministic_migration_order_and_keep_zero_backups() {
    let mut base = MemFs::from_files(BTreeMap::from([
        (META_FILE.into(), META_V1.as_bytes().to_vec()),
        ("state.runtime-meta.mws".into(), enc_rmeta(1, b"x")),
    ]));
    let mut reg = builtin();
    reg.add(meta_step(1, "base:stone", "base:rock")).unwrap();
    reg.add(Box::new(StateTag(
        Scope::State("runtime-meta".into()),
        1,
        0x05,
    )))
    .unwrap();
    let t = tgts(2, 1, &[("runtime-meta", 2)]);
    let opts = Options {
        stamp: 77,
        keep_backups: 3,
        ..Options::default()
    };
    let (mut a, mut b) = (base.clone(), base.clone());
    assert_eq!(
        migrate(&mut a, &reg, &t, &opts),
        migrate(&mut b, &reg, &t, &opts)
    );
    assert_eq!(a.files, b.files);

    let zero = Options {
        stamp: 88,
        keep_backups: 0,
        ..Options::default()
    };
    let rz = migrate(&mut base, &reg, &t, &zero);
    assert_eq!((rz.outcome, rz.backup), (Outcome::Migrated, None));
    assert!(base.files.keys().all(|k| !k.starts_with("backup.")));
}
