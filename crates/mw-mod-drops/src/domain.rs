//! 掉落域：`check` / `apply`。玩家一侧的账与容量不在这里。

use crate::{DropsRead, DropsStage, Intent, NewDrop, Plan, DROPS_ID};
use mw_runtime::action::{Checked, Domain, Ledger, Pin, Place, Reject, ResKey, Scope};

/// 单次生成最多拆成的堆数。
pub const MAX_STACKS: u32 = 64;

/// 掉落域。
pub struct DropsDomain;

fn pin(view: &dyn DropsRead) -> Pin {
    Pin {
        scope: Scope::whole(DROPS_ID),
        rev: view.rev(),
    }
}

fn key_of(d: &mw_drops::ItemDrop) -> ResKey {
    ResKey::new(d.key.clone(), d.data.clone())
}

fn spawn_plan(view: &dyn DropsRead, intent: &Intent) -> Result<Plan, Reject> {
    let Intent::Spawn {
        pos,
        key,
        count,
        vel,
        delay_ms,
    } = intent
    else {
        return Err(Reject::Invalid("不是生成意图"));
    };
    let vel = vel.unwrap_or([0.0; 3]);
    if *count == 0 {
        return Err(Reject::Invalid("掉落物数量必须大于 0"));
    }
    if pos.iter().chain(&vel).any(|v| !v.is_finite()) {
        return Err(Reject::Invalid("坐标或初速不是有限数"));
    }
    if key.data.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(Reject::Invalid("附加数据键重复"));
    }
    let key = ResKey::new(key.item.clone(), key.data.clone());
    let item = view.item_id(&key.item).ok_or(Reject::Missing)?;
    let max = view.max_stack(&key.item).ok_or(Reject::Missing)?.max(1);
    if count.div_ceil(max) > MAX_STACKS {
        return Err(Reject::Invalid("单次生成的堆数过多"));
    }
    let mut stacks = vec![max; (count / max) as usize];
    if count % max > 0 {
        stacks.push(count % max);
    }
    Ok(Plan::Spawn {
        pos: *pos,
        vel,
        item,
        key,
        stacks,
        delay_ms: *delay_ms,
    })
}

fn take_plan(view: &dyn DropsRead, id: u64, max: u32, expect: Option<u64>) -> Result<Plan, Reject> {
    if max == 0 {
        return Err(Reject::Invalid("拾取上限必须大于 0"));
    }
    let drop = view.get(id).ok_or(Reject::Missing)?;
    if let Some(expected) = expect.filter(|e| *e != view.rev()) {
        return Err(Reject::Stale {
            scope: Scope::whole(DROPS_ID),
            expected,
            actual: view.rev(),
        });
    }
    if drop.delay > 0.0 {
        return Err(Reject::Invalid("拾取冷却中"));
    }
    if drop.key.is_empty() {
        return Err(Reject::Invalid("掉落物没有稳定键"));
    }
    let take = max.min(drop.count);
    Ok(Plan::Take {
        id,
        take,
        left: drop.count - take,
        key: key_of(drop),
    })
}

impl Domain for DropsDomain {
    const ID: &'static str = DROPS_ID;
    type Intent = Intent;
    type Plan = Plan;
    type View = dyn DropsRead;
    type Stage = DropsStage;

    fn check(view: &Self::View, intent: &Self::Intent) -> Result<Checked<Plan>, Reject> {
        let plan = match intent {
            Intent::Spawn { .. } => spawn_plan(view, intent)?,
            Intent::Take { id, max, expect } => take_plan(view, *id, *max, *expect)?,
        };
        let mut ledger = Ledger::default();
        let (reads, writes) = match &plan {
            Plan::Spawn { key, stacks, .. } => {
                let n: u32 = stacks.iter().sum();
                ledger.push(key.clone(), Place::Ground(0), i64::from(n));
                (Vec::new(), vec![pin(view)])
            }
            Plan::Take { id, take, key, .. } => {
                ledger.push(key.clone(), Place::Ground(*id), -i64::from(*take));
                (vec![pin(view)], vec![pin(view)])
            }
        };
        Ok(Checked {
            plan,
            reads,
            writes,
            ledger,
        })
    }

    fn apply(view: &Self::View, stage: &mut Self::Stage, plan: &Plan) -> Result<(), Reject> {
        match plan {
            Plan::Spawn {
                pos,
                vel,
                item,
                key,
                stacks,
                delay_ms,
            } => {
                for count in stacks {
                    stage.spawns.push(NewDrop {
                        pos: *pos,
                        vel: *vel,
                        item: *item,
                        key: key.clone(),
                        count: *count,
                        delay_ms: *delay_ms,
                    });
                }
            }
            Plan::Take { id, take, key, .. } => {
                let drop = view.get(*id).ok_or(Reject::Missing)?;
                if key_of(drop) != *key {
                    return Err(Reject::Conflict);
                }
                let now = stage.count_of(*id).unwrap_or(drop.count);
                if now < *take {
                    return Err(Reject::Conflict);
                }
                stage.counts.insert(*id, now - *take);
            }
        }
        Ok(())
    }
}
