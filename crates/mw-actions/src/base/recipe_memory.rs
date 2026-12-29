//! 合成器记住配方。换配方或清掉时把不再要的格里的料退回背包，放不下的留在格里（漏斗能抽走）。

use super::keys::res_key;
use super::player_ops::{player_part, Book};
use super::{BasePlans, BaseViews};
use crate::{ContainerOp, Part};
use mw_mod_containers::crafter::{CRAFTER_BLOCK, CRAFTER_OUTPUT, CRAFTER_SLOTS};
use mw_mod_containers::{ContainersDomain, Intent as BoxIntent, Memory, CONTAINERS_ID};
use mw_mod_player::Op;
use mw_runtime::action::{Domain, Ledger, Pin, Reject, ResKey, Scope, ScopeKey};
use mw_world::Coord;

/// 线上编码。slot 必须为 0；count 为配方在配方表里的序号加一，0 为清掉。
pub const SET: u8 = 40;
/// 照合成格里现在的摆法记下，count 为 1。
pub const RECORD: u8 = 41;
/// 改做法：count 为 1 时按信号做，0 时料齐就做。
pub const PULSE: u8 = 42;

/// 把复制来的配方套上：count 低位同 [`SET`]，最高位（[`PASTE_PULSE`]）为按信号做。
pub const PASTE: u8 = 43;
/// 切换指定空合成槽位的禁用/启用状态：slot 为 `0..9`，count 为 0 切换、1 禁用、2 启用。
pub const TOGGLE_SLOT: u8 = 44;
/// [`PASTE`] 的 count 里表示按信号做的那一位。
pub const PASTE_PULSE: u32 = 1 << 31;

/// 这个操作号归本模块。
pub(super) fn handles(kind: u8) -> bool {
    (SET..=TOGGLE_SLOT).contains(&kind)
}

struct Return {
    slot: u32,
    key: ResKey,
    from: (ResKey, u32),
    to: Option<(ResKey, u32)>,
    count: u32,
}

fn next_memory(
    v: &BaseViews<'_>,
    pos: [Coord; 3],
    op: &ContainerOp,
) -> Result<Option<Memory>, Reject> {
    let block = v.terrain.block(pos).ok_or(Reject::Missing)?;
    let crafter = v
        .terrain
        .break_spec(block)
        .is_some_and(|s| s.name == CRAFTER_BLOCK);
    if !crafter || (op.kind != TOGGLE_SLOT && op.slot != 0) {
        return Err(Reject::Invalid("这里不是合成器"));
    }
    let chest = v.containers.chest(pos);
    let held = chest.and_then(|c| c.memory()).cloned();
    let pulse = held.as_ref().is_some_and(|m| m.pulse);
    let disabled = held.as_ref().map_or(0, |m| m.disabled);
    let items = v.player.registry();
    let recipes = v.player.recipes();
    match op.kind {
        SET if op.count == 0 => Ok((disabled != 0).then(|| Memory {
            disabled,
            ..Memory::empty()
        })),
        SET | PASTE => {
            let (number, pulse) = match op.kind {
                PASTE => (op.count & !PASTE_PULSE, op.count & PASTE_PULSE != 0),
                _ => (op.count, pulse),
            };
            let at = (number as usize).checked_sub(1);
            let recipe = at.and_then(|i| recipes.all().get(i));
            let memory = recipe.and_then(|r| Memory::of(r, items));
            let memory = memory.ok_or(Reject::Invalid("合成器做不了这条配方"))?;
            let required = memory
                .cells
                .iter()
                .enumerate()
                .fold(0u16, |acc, (i, c)| acc | (u16::from(c.is_some()) << i));
            Ok(Some(Memory {
                pulse,
                disabled: disabled & !required,
                ..memory
            }))
        }
        RECORD => {
            let slots = chest.map(|c| c.slots()).ok_or(Reject::Missing)?;
            let memory = Memory::record(slots, items, recipes);
            let memory = memory.ok_or(Reject::Invalid("现在的摆法不成配方"))?;
            let required = memory
                .cells
                .iter()
                .enumerate()
                .fold(0u16, |acc, (i, c)| acc | (u16::from(c.is_some()) << i));
            Ok(Some(Memory {
                pulse,
                disabled: disabled & !required,
                ..memory
            }))
        }
        PULSE => {
            let memory = held.ok_or(Reject::Invalid("先选配方"))?;
            Ok(Some(Memory {
                pulse: op.count == 1,
                ..memory
            }))
        }
        TOGGLE_SLOT => {
            let slot = usize::from(op.slot);
            if slot >= mw_mod_containers::GRID_CELLS {
                return Err(Reject::Invalid("槽位超出合成格范围"));
            }
            let slots = chest.map(|c| c.slots()).ok_or(Reject::Missing)?;
            if slots.get(slot).is_some_and(Option::is_some) {
                return Err(Reject::Invalid("只能切换空槽位的禁用状态"));
            }
            let mut memory = held.unwrap_or_else(Memory::empty);
            let next_disabled = match op.count {
                1 => true,
                2 => false,
                _ => !memory.is_disabled(slot),
            };
            if next_disabled && !memory.is_free_mode() && memory.cells[slot].is_some() {
                return Err(Reject::Invalid("该格属于当前配方，请先清掉配方"));
            }
            let bit = 1u16 << slot;
            if next_disabled {
                memory.disabled |= bit;
            } else {
                memory.disabled &= !bit;
            }
            Ok((!(memory.is_free_mode() && memory.disabled == 0)).then_some(memory))
        }
        _ => return Err(Reject::Invalid("未知的合成器指令")),
    }
}

fn plan_return(
    v: &BaseViews<'_>,
    who: u64,
    pos: [Coord; 3],
    kind: u8,
    next: Option<&Memory>,
) -> Result<Vec<Return>, Reject> {
    // 切换只动空格，没有料要退。
    if kind == PULSE || kind == TOGGLE_SLOT {
        return Ok(Vec::new());
    }
    let Some(chest) = v.containers.chest(pos) else {
        return Ok(Vec::new());
    };
    let items = v.player.registry();
    let mut trial = v.player.core(who).ok_or(Reject::Missing)?.active().clone();
    let mut out = Vec::new();
    for (i, slot) in chest.slots().iter().take(CRAFTER_OUTPUT).enumerate() {
        let Some(stack) = *slot else { continue };
        let surplus = next.is_none_or(|m| !m.wants(i, &stack, items));
        if !surplus {
            continue;
        }
        let left_count = trial.give(items, stack).map_or(0, |r| r.count);
        let count = stack.count.saturating_sub(left_count);
        if count == 0 {
            continue;
        }
        let key = res_key(items, stack);
        let to = (left_count > 0).then(|| (key.clone(), left_count));
        out.push(Return {
            slot: i as u32,
            from: (key.clone(), stack.count),
            to,
            key,
            count,
        });
    }
    Ok(out)
}

pub(super) fn check_containers(
    v: &BaseViews<'_>,
    who: u64,
    pos: [Coord; 3],
    op: &ContainerOp,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let next = next_memory(v, pos, op)?;
    let returns = plan_return(v, who, pos, op.kind, next.as_ref())?;
    let pin = Pin {
        scope: Scope {
            domain: CONTAINERS_ID,
            key: ScopeKey::Block(pos),
        },
        rev: v.containers.rev(pos),
    };
    let mut ledger = Ledger::default();
    plans.containers = None;
    plans.extra_containers.clear();
    for (idx, r) in returns.into_iter().enumerate() {
        let intent = BoxIntent::Swap {
            pos,
            slot: r.slot,
            from: Some(r.from),
            to: r.to,
            expect: None,
        };
        let checked = ContainersDomain::check(v.containers, &intent)?;
        ledger.append(checked.ledger);
        if idx == 0 {
            plans.containers = Some(checked.plan);
        } else {
            plans.extra_containers.push(checked.plan);
        }
    }
    plans.memory = Some((pos, CRAFTER_SLOTS as u32, next.map(Box::new)));
    Ok(Part {
        domain: CONTAINERS_ID,
        reads: vec![pin],
        writes: vec![pin],
        ledger,
    })
}

pub(super) fn check_player(
    v: &BaseViews<'_>,
    who: u64,
    pos: [Coord; 3],
    op: &ContainerOp,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let next = next_memory(v, pos, op)?;
    let ops = plan_return(v, who, pos, op.kind, next.as_ref())?
        .into_iter()
        .map(|r| {
            let give = Op::Give {
                key: r.key,
                count: r.count,
            };
            (give, Book::Transfer)
        })
        .collect();
    player_part(v, who, ops, plans)
}
