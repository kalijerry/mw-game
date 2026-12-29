//! 存档故障注入测试：验证双缓冲槽位原子提交、校验不符拒绝与旧版 v1 元数据兼容。

use mw_runtime::{
    BuildError, Builder, Module, ModuleSet, RawCmd, SaveError, System, Wake, WorldConfig,
};
use mw_save::{StateStore, Writer};
use std::collections::BTreeMap;

#[derive(Default)]
struct FaultStore {
    data: BTreeMap<String, Vec<u8>>,
    fail_on: Option<String>,
}

impl StateStore for FaultStore {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, mw_save::SaveError> {
        Ok(self.data.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), mw_save::SaveError> {
        if self.fail_on.as_deref() == Some(domain) {
            return Err(mw_save::SaveError::Io(std::io::Error::other("injected")));
        }
        self.data.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

struct ValSys(&'static str, u64);
impl System for ValSys {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        self.0
    }
    fn version(&self) -> u32 {
        1
    }
    fn tick(&mut self, _: &mut mw_runtime::Context<'_>) -> Wake {
        Wake::EveryTick
    }
    fn command(&mut self, _: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        self.1 += u64::from_le_bytes(payload.try_into().map_err(|_| "bad")?);
        Ok(self.1.to_le_bytes().to_vec())
    }
    fn snapshot(&self) -> u64 {
        self.1
    }
    fn save(&self) -> Vec<u8> {
        self.1.to_le_bytes().to_vec()
    }
    fn restore(&self, ver: u32, bytes: &[u8]) -> Result<Self, String> {
        if ver != 1 {
            return Err("version mismatch".into());
        }
        Ok(Self(
            self.0,
            u64::from_le_bytes(bytes.try_into().map_err(|_| "bad")?),
        ))
    }
}

struct ValMod(&'static str);
impl Module for ValMod {
    fn id(&self) -> &'static str {
        self.0
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(ValSys(self.0, 0))
    }
}

fn world() -> mw_runtime::World {
    let mut set = ModuleSet::new();
    set.add(ValMod("base:a")).add(ValMod("base:b"));
    set.build(WorldConfig::default()).unwrap()
}

fn add(w: &mut mw_runtime::World, op: u64, target: &str, delta: u64) {
    let expected_revision = w.snapshot_of::<u64>(target).unwrap().0;
    w.submit(RawCmd {
        player: 1,
        op,
        expected_revision,
        target: target.into(),
        payload: delta.to_le_bytes().to_vec(),
    })
    .unwrap();
}

#[test]
fn partial_domain_write_failure_preserves_previous_generation() {
    let mut store = FaultStore::default();
    let mut w = world();
    add(&mut w, 1, "base:a", 10);
    add(&mut w, 2, "base:b", 20);
    w.advance(100).unwrap();
    let gen1 = w.digest();
    w.save(&mut store).unwrap();

    add(&mut w, 3, "base:a", 5);
    add(&mut w, 4, "base:b", 25);
    w.advance(150).unwrap();
    let gen2 = w.digest();

    // 第一次保存失败：第 2 个域的备用槽写入失败。
    store.fail_on = Some("base-b_alt".into());
    assert!(matches!(w.save(&mut store), Err(SaveError::Store(_))));

    // 失败后再保存一次且仍失败：确认仍未覆写上一代槽 0。
    store.fail_on = Some("base-a_alt".into());
    assert!(matches!(w.save(&mut store), Err(SaveError::Store(_))));

    let mut reloaded = world();
    reloaded.load(&mut store).unwrap();
    assert_eq!(reloaded.digest(), gen1);
    assert_eq!(reloaded.now_ms(), 100);
    assert_eq!(reloaded.snapshot_of::<u64>("base:a"), Some((1, &10)));
    assert_eq!(reloaded.snapshot_of::<u64>("base:b"), Some((1, &20)));

    // 解除故障后重新提交应完整推进到第 2 代。
    store.fail_on = None;
    w.save(&mut store).unwrap();
    let mut reloaded2 = world();
    reloaded2.load(&mut store).unwrap();
    assert_eq!(reloaded2.digest(), gen2);
}

#[test]
fn meta_write_failure_preserves_previous_generation() {
    let mut store = FaultStore::default();
    let mut w = world();
    add(&mut w, 1, "base:a", 7);
    w.advance(50).unwrap();
    let gen1 = w.digest();
    w.save(&mut store).unwrap();

    add(&mut w, 2, "base:a", 30);
    w.advance(100).unwrap();
    store.fail_on = Some("runtime-meta".into());
    assert!(matches!(w.save(&mut store), Err(SaveError::Store(_))));

    let mut reloaded = world();
    reloaded.load(&mut store).unwrap();
    assert_eq!(reloaded.digest(), gen1);
    assert_eq!(reloaded.snapshot_of::<u64>("base:a"), Some((1, &7)));
}

#[test]
fn corrupted_domain_checksum_is_rejected_without_partial_restore() {
    let mut store = FaultStore::default();
    let mut w = world();
    add(&mut w, 1, "base:a", 42);
    w.save(&mut store).unwrap();

    // 篡改槽 0 域数据的最后一个字节。
    let bytes = store.data.get_mut("base-a").unwrap();
    *bytes.last_mut().unwrap() ^= 0xff;

    let mut dst = world();
    add(&mut dst, 9, "base:b", 88);
    let before = dst.digest();
    assert!(matches!(
        dst.load(&mut store),
        Err(SaveError::Restore { domain, .. }) if domain == "base:a"
    ));
    assert_eq!(dst.digest(), before);
}

#[test]
fn legacy_v1_meta_remains_readable_and_upgrades_to_alt_slot() {
    let mut store = FaultStore::default();
    // 构造旧版 runtime-meta v1（无槽位与校验值字段）。
    let mut meta = Writer::new();
    meta.u32(1) // META_VERSION_LEGACY
        .u64(50) // now_ms
        .u64(0) // dropped_events
        .u32(0) // table kinds
        .u32(0) // commands: entries
        .u32(1) // known_domains len
        .str("base:a")
        .u32(1) // nodes len
        .str("base:a")
        .u64(1) // revision
        .u8(1)
        .u64(100); // due = Some(100)
    store.data.insert("runtime-meta".into(), meta.finish());

    let mut dom = Writer::new();
    dom.u32(1).bytes(&123_u64.to_le_bytes());
    let legacy_dom = dom.finish();
    store.data.insert("base-a".into(), legacy_dom.clone());

    let mut set = ModuleSet::new();
    set.add(ValMod("base:a"));
    let mut w = set.build(WorldConfig::default()).unwrap();
    w.load(&mut store).unwrap();
    assert_eq!(w.now_ms(), 50);
    assert_eq!(w.snapshot_of::<u64>("base:a"), Some((1, &123)));

    add(&mut w, 1, "base:a", 7);
    w.save(&mut store).unwrap();
    // 升级后写入备用槽 base-a_alt，旧槽 base-a 原字节未动。
    assert_eq!(store.data["base-a"], legacy_dom);
    assert!(store.data.contains_key("base-a_alt"));

    let mut w2 = set.build(WorldConfig::default()).unwrap();
    w2.load(&mut store).unwrap();
    assert_eq!(w2.snapshot_of::<u64>("base:a"), Some((2, &130)));
}
