//! 窗口里整格移进箱子（Shift 加点击背包格）。种类 5：`slot` 是主背包格序号，
//! `count` 是界面看到的件数上限。实际件数取背包格现有数、`count` 与箱子放得下的最小值，
//! 放不下的留在原格。箱子一侧用“放入”，先补同种未满格再填空格，与背包的移动规则一致。
//! 熔炉不收整批放入：按格号挑第一个收得下的格（输出格不收，燃料格只收燃料，
//! 只能当燃料的不进原料格），只填这一格。

use crate::base::keys::res_key;
use crate::base::player_ops::{player_part, Book};
use crate::base::{BasePlans, BaseViews};
use crate::{ContainerOp, Part};
use mw_mod_containers::{
    fuel_burn_ms, ContainersDomain, Dir, FurnaceKind, Intent as BoxIntent, FURNACE_FUEL_SLOT,
    FURNACE_OUTPUT_SLOT,
};
use mw_mod_player::Op;
use mw_runtime::action::{Domain, Reject, ResKey};
use mw_world::Coord;

/// 种类编号。
pub(crate) const QUICK_IN: u8 = 5;

/// 熔炉里接这一种物品的第一格和还放得下几件。
fn furnace_slot(
    slots: &[Option<(ResKey, u32)>],
    key: &ResKey,
    cap: u32,
    fuel_only: bool,
    kind: FurnaceKind,
) -> Option<(u32, u32)> {
    slots.iter().zip(0u32..).find_map(|(have, slot)| {
        let barred = slot == FURNACE_OUTPUT_SLOT
            || (slot == FURNACE_FUEL_SLOT && fuel_burn_ms(&key.item).is_none())
            || (slot < FURNACE_FUEL_SLOT && (fuel_only || !kind.accepts_input(&key.item)));
        let room = match have {
            None => cap,
            Some((k, n)) if k == key => cap.saturating_sub(*n),
            Some(_) => 0,
        };
        (!barred && room > 0).then_some((slot, room))
    })
}

/// 要移动的物品键、件数，熔炉另给落到哪一格。
fn plan(
    views: &BaseViews<'_>,
    player: u64,
    pos: [Coord; 3],
    op: &ContainerOp,
) -> Result<(ResKey, u32, Option<u32>), Reject> {
    let reg = views.player.registry();
    let stack = views
        .player
        .core(player)
        .ok_or(Reject::Missing)?
        .active()
        .inv
        .get(usize::from(op.slot))
        .ok_or(Reject::Missing)?;
    let key = res_key(reg, stack);
    let chest = views.containers.chest(pos).ok_or(Reject::Missing)?;
    let top = views
        .containers
        .max_stack(&key.item)
        .ok_or(Reject::Invalid("物品未登记"))?;
    let want = stack.count.min(op.count.max(1));
    if chest.is_furnace() {
        let Some((slot, room)) = furnace_slot(
            &chest.keyed(),
            &key,
            top,
            views.containers.fuel_only(&key.item),
            chest.furnace_kind(),
        ) else {
            return Err(Reject::NoSpace { key, short: want });
        };
        return Ok((key, want.min(room), Some(slot)));
    }
    let room_cap = chest.slot_cap().unwrap_or(top);
    let room: u64 = chest
        .keyed()
        .into_iter()
        .map(|c| match c {
            None => u64::from(room_cap),
            Some((k, n)) if k == key => u64::from(room_cap.saturating_sub(n)),
            Some(_) => 0,
        })
        .sum();
    // 换算抽屉里整格放大件按整件算。
    let room = mw_mod_containers::large_room(chest, views.containers.pairs(), &key)
        .map_or(room, u64::from);
    let n = u32::try_from(u64::from(want).min(room)).unwrap_or(want);
    if n == 0 {
        return Err(Reject::NoSpace { key, short: want });
    }
    Ok((key, n, None))
}

pub(crate) fn check_boxes(
    views: &BaseViews<'_>,
    player: u64,
    pos: [Coord; 3],
    op: &ContainerOp,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let (key, n, slot) = plan(views, player, pos, op)?;
    let intent = match slot {
        Some(slot) => BoxIntent::Transfer {
            pos,
            slot,
            count: n,
            dir: Dir::FromPlayer,
            key,
            expect: None,
        },
        None => BoxIntent::Put {
            pos,
            stacks: vec![(key, n)],
            expect: None,
        },
    };
    let checked = ContainersDomain::check(views.containers, &intent)?;
    plans.containers = Some(checked.plan.clone());
    Ok(Part::of::<ContainersDomain>(&checked))
}

pub(crate) fn check_transfer(
    views: &BaseViews<'_>,
    player: u64,
    pos: [Coord; 3],
    op: &ContainerOp,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let (key, count, _) = plan(views, player, pos, op)?;
    let take = Op::TakeSlot {
        slot: op.slot,
        key,
        count,
    };
    player_part(views, player, vec![(take, Book::Transfer)], plans)
}
