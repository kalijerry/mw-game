//! 测试共用：小物品表与单步执行辅助。

#![allow(dead_code)]

use mw_items::ItemRegistry;
use mw_mod_drops::{commit, DropsDomain, DropsRead, DropsStage, DropsSystem, Intent, Plan};
use mw_runtime::action::{Checked, Domain, Ledger, Reject, ResKey};
use std::sync::Arc;

pub fn items() -> Arc<ItemRegistry> {
    Arc::new(
        ItemRegistry::from_json(
            r#"{"items":[
            {"key":"stone","name":"石","category":"material","max_stack":64},
            {"key":"gear","name":"件","category":"material","max_stack":16}
        ]}"#,
        )
        .unwrap(),
    )
}

pub fn sys() -> DropsSystem {
    DropsSystem::empty().with_items(items())
}

pub fn plain(n: &str) -> ResKey {
    ResKey::plain(n)
}

pub fn painted(n: &str, c: u8) -> ResKey {
    ResKey::new(n, vec![("bag.color".into(), vec![c])])
}

pub fn spawn(key: ResKey, count: u32, pos: [f32; 3]) -> Intent {
    Intent::Spawn {
        pos,
        key,
        count,
        vel: None,
        delay_ms: 0,
    }
}

pub fn take(id: u64, max: u32) -> Intent {
    Intent::Take {
        id,
        max,
        expect: None,
    }
}

pub fn check(s: &DropsSystem, intent: &Intent) -> Result<Checked<Plan>, Reject> {
    DropsDomain::check(s as &dyn DropsRead, intent)
}

/// 核对、应用、提交一个意图，返回账。
pub fn run(s: &mut DropsSystem, intent: &Intent) -> Result<Ledger, Reject> {
    let checked = check(s, intent)?;
    let mut stage = DropsStage::default();
    DropsDomain::apply(s as &dyn DropsRead, &mut stage, &checked.plan)?;
    commit(s, stage, 0);
    Ok(checked.ledger)
}

pub fn count_all(s: &DropsSystem) -> u32 {
    s.iter().map(|d| d.count).sum()
}
