//! 玩法包工厂：每个维度各得一份独立实例，内置开关与额外包随工厂复制。

use mw_play::{GameplayPack, PackConfig, PackCtorFn, PackFactory};
use std::sync::{Arc, Mutex};

struct Counter;

impl GameplayPack for Counter {
    fn id(&self) -> &'static str {
        "test:counter"
    }
}

/// 返回工厂和它累计造出的实例数。
fn factory() -> (PackFactory, Arc<Mutex<usize>>) {
    let made = Arc::new(Mutex::new(0));
    let log = made.clone();
    let f = PackFactory::sandbox_only().with_pack(PackCtorFn::new(move || {
        *log.lock().unwrap() += 1;
        Box::new(Counter)
    }));
    (f, made)
}

#[test]
fn each_dimension_builds_its_own_instances() {
    let (f, made) = factory();
    let a = f.config_for("base:overworld");
    let b = f.config_for("base:nether");
    assert_eq!((a.packs.len(), b.packs.len()), (1, 1));
    assert_eq!(*made.lock().unwrap(), 2);
}

#[test]
fn repeated_calls_for_one_dimension_are_still_fresh() {
    let (f, made) = factory();
    let _first = f.config_for("base:overworld");
    let _second = f.config_for("base:overworld");
    assert_eq!(*made.lock().unwrap(), 2);
}

#[test]
fn flags_are_copied_into_every_config() {
    let f = PackFactory::from_flags(true, false, true, false, true);
    for dim in ["base:overworld", "base:nether"] {
        let c = f.config_for(dim);
        assert!(c.enable_factory && !c.enable_vault && c.enable_farm);
        assert!(!c.enable_husbandry && c.enable_combat && c.packs.is_empty());
    }
    let d = PackFactory::builtin().config_for("base:overworld");
    let want = PackConfig::default();
    assert_eq!(d.enable_factory, want.enable_factory);
    assert_eq!(d.enable_combat, want.enable_combat);
}
