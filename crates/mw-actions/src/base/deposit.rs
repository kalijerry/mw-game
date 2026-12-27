//! 背包升级的一键存入。种类 6：把主背包（快捷栏与锁定格除外）和收纳包里、箱子里已有
//! 同种的物品存进这只箱子。放得下多少存多少，剩下的留在原格；熔炉和换算抽屉不收。

use crate::base::keys::res_key;
use crate::base::player_ops::{player_part, Book};
use crate::base::{BasePlans, BaseViews};
use crate::Part;
use mw_mod_containers::{ContainersDomain, Intent as BoxIntent};
use mw_mod_player::Op;
use mw_runtime::action::{Domain, Reject, ResKey};
use mw_world::Coord;

/// 种类编号。
pub(crate) const DEPOSIT: u8 = 6;

/// 一格要搬走的东西。
struct Move {
    packed: bool,
    slot: u16,
    key: ResKey,
    count: u32,
}

fn plan(views: &BaseViews<'_>, player: u64, pos: [Coord; 3]) -> Result<Vec<Move>, Reject> {
    let reg = views.player.registry();
    let inv = views.player.core(player).ok_or(Reject::Missing)?.active();
    let chest = views.containers.chest(pos).ok_or(Reject::Missing)?;
    if chest.is_furnace() {
        return Err(Reject::Invalid("熔炉不收一键存入"));
    }
    let mut cells = chest.keyed();
    let in_box: Vec<_> = cells
        .iter()
        .flatten()
        .filter_map(|(k, _)| reg.id(&k.item))
        .collect();
    let mut moves = Vec::new();
    for (packed, i) in inv.deposit_cells(reg, &in_box) {
        let from = if packed { &inv.pack } else { &inv.inv };
        let Some(stack) = from.get(i) else { continue };
        let key = res_key(reg, stack);
        if mw_mod_containers::large_room(chest, views.containers.pairs(), &key).is_some() {
            continue;
        }
        let top = views
            .containers
            .max_stack(&key.item)
            .ok_or(Reject::Invalid("物品未登记"))?;
        let cap = chest.slot_cap().unwrap_or(top);
        // 在箱子的镜像上试放：先补同种未满格，再填空格。
        let mut left = stack.count;
        // 抽屉柜一种物品只占一格，不往空格里放。
        let passes: &[bool] = match chest.slot_cap() {
            Some(_) => &[false],
            None => &[false, true],
        };
        for &empty in passes {
            for cell in cells.iter_mut() {
                let have = match cell {
                    Some((k, n)) if !empty && *k == key => *n,
                    None if empty => 0,
                    _ => continue,
                };
                let n = cap.saturating_sub(have).min(left);
                if n > 0 {
                    *cell = Some((key.clone(), have + n));
                    left -= n;
                }
            }
        }
        if left < stack.count {
            moves.push(Move {
                packed,
                slot: i as u16,
                count: stack.count - left,
                key,
            });
        }
    }
    if moves.is_empty() {
        return Err(Reject::Invalid("没有可存入的物品"));
    }
    Ok(moves)
}

pub(crate) fn check_boxes(
    views: &BaseViews<'_>,
    player: u64,
    pos: [Coord; 3],
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let stacks = plan(views, player, pos)?
        .into_iter()
        .map(|m| (m.key, m.count))
        .collect();
    let intent = BoxIntent::Put {
        pos,
        stacks,
        expect: None,
    };
    let checked = ContainersDomain::check(views.containers, &intent)?;
    plans.containers = Some(checked.plan.clone());
    Ok(Part::of::<ContainersDomain>(&checked))
}

pub(crate) fn check_transfer(
    views: &BaseViews<'_>,
    player: u64,
    pos: [Coord; 3],
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let takes = plan(views, player, pos)?
        .into_iter()
        .map(|m| {
            let (slot, key, count) = (m.slot, m.key, m.count);
            let op = if m.packed {
                Op::TakePack { slot, key, count }
            } else {
                Op::TakeSlot { slot, key, count }
            };
            (op, Book::Transfer)
        })
        .collect();
    player_part(views, player, takes, plans)
}
