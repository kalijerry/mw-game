//! 合成器记住配方。只改记录，不动格子里的东西。

use super::{BasePlans, BaseViews};
use crate::{ContainerOp, Part};
use mw_mod_containers::crafter::{CRAFTER_BLOCK, CRAFTER_SLOTS};
use mw_mod_containers::{Memory, CONTAINERS_ID};
use mw_runtime::action::{Ledger, Pin, Reject, Scope, ScopeKey};
use mw_world::Coord;

/// 线上编码。slot 必须为 0；count 为配方在配方表里的序号加一，0 为清掉。
pub const SET: u8 = 40;
/// 照合成格里现在的摆法记下，count 为 1。
pub const RECORD: u8 = 41;
/// 改做法：count 为 1 时按信号做，0 时料齐就做。
pub const PULSE: u8 = 42;

/// 把复制来的配方套上：count 低位同 [`SET`]，最高位（[`PASTE_PULSE`]）为按信号做。
pub const PASTE: u8 = 43;
/// [`PASTE`] 的 count 里表示按信号做的那一位。
pub const PASTE_PULSE: u32 = 1 << 31;

/// 这个操作号归本模块。
pub(super) fn handles(kind: u8) -> bool {
    (SET..=PASTE).contains(&kind)
}

pub(super) fn check(
    v: &BaseViews<'_>,
    pos: [Coord; 3],
    op: &ContainerOp,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let block = v.terrain.block(pos).ok_or(Reject::Missing)?;
    let crafter = v
        .terrain
        .break_spec(block)
        .is_some_and(|s| s.name == CRAFTER_BLOCK);
    if op.slot != 0 || !crafter {
        return Err(Reject::Invalid("这里不是合成器"));
    }
    let chest = v.containers.chest(pos);
    let held = chest.and_then(|c| c.memory()).cloned();
    let pulse = held.as_ref().is_some_and(|m| m.pulse);
    let items = v.player.registry();
    let recipes = v.player.recipes();
    let next = match op.kind {
        SET if op.count == 0 => None,
        SET | PASTE => {
            let (number, pulse) = match op.kind {
                PASTE => (op.count & !PASTE_PULSE, op.count & PASTE_PULSE != 0),
                _ => (op.count, pulse),
            };
            let at = (number as usize).checked_sub(1);
            let recipe = at.and_then(|i| recipes.all().get(i));
            let memory = recipe.and_then(|r| Memory::of(r, items));
            let memory = memory.ok_or(Reject::Invalid("合成器做不了这条配方"))?;
            Some(Memory { pulse, ..memory })
        }
        RECORD => {
            let slots = chest.map(|c| c.slots()).ok_or(Reject::Missing)?;
            let memory = Memory::record(slots, items, recipes);
            let memory = memory.ok_or(Reject::Invalid("现在的摆法不成配方"))?;
            Some(Memory { pulse, ..memory })
        }
        _ => {
            let memory = held.ok_or(Reject::Invalid("先选配方"))?;
            Some(Memory {
                pulse: op.count == 1,
                ..memory
            })
        }
    };
    let pin = Pin {
        scope: Scope {
            domain: CONTAINERS_ID,
            key: ScopeKey::Block(pos),
        },
        rev: v.containers.rev(pos),
    };
    plans.memory = Some((pos, CRAFTER_SLOTS as u32, next.map(Box::new)));
    Ok(Part {
        domain: CONTAINERS_ID,
        reads: vec![pin],
        writes: vec![pin],
        ledger: Ledger::default(),
    })
}
