//! 供料口接多台机器的编号编码、流体整批装罐、流体回收与未写明副产物/容器回库。

use std::collections::BTreeMap;

use mw_factory_host::FactoryState as Factory;
use mw_items::{ItemId, ItemRegistry};
use mw_machine::{Machine, Recipe};
use mw_vault::card::{Amount, MachineId};
use mw_vault::engine::Stall;
use mw_vault::feed::{assign_tanks, PushBlock, Tank};
use mw_vault::media::Medium;
use mw_vault::vault::Stock;

const SIDE_SHIFT: u32 = 29;
const PORT_MASK: u32 = (1 << SIDE_SHIFT) - 1;

/// 把 `(供料口编号, 邻面序号 0..6)` 编成互不冲突的机器编号。
/// 顶 3 位取 `1..=6`；顶 3 位为 0 的旧存档编号仍指供料口旁的第一台机器。
pub(crate) fn port_machine_id(port_id: u32, side: usize) -> MachineId {
    debug_assert!(side < 6 && port_id <= PORT_MASK);
    (((side as u32) + 1) << SIDE_SHIFT) | (port_id & PORT_MASK)
}

/// 拆出 `(供料口编号, 邻面序号)`；旧存档编号的邻面为 `None`。
pub(crate) fn split_machine_id(id: MachineId) -> (u32, Option<usize>) {
    let tag = id >> SIDE_SHIFT;
    let side = (1..=6).contains(&tag).then(|| (tag - 1) as usize);
    (id & PORT_MASK, side)
}

/// 汇总数量映射，避免同一资源在多个槽位重复时漏算。
pub(super) fn sum_amounts(rows: impl Iterator<Item = (u32, u64)>) -> BTreeMap<u32, u64> {
    let mut map = BTreeMap::new();
    for (k, n) in rows {
        *map.entry(k).or_insert(0) += n;
    }
    map
}

/// 配方输入与给定物品、流体集合是否一致。
pub(super) fn recipe_fits_inputs(
    r: &Recipe,
    items: &BTreeMap<u32, u64>,
    fluids: &BTreeMap<u32, u64>,
) -> bool {
    let ri = sum_amounts(r.inputs.iter().map(|&(k, n)| (k, u64::from(n))));
    let rf = sum_amounts(r.fluids.inputs.iter().map(|&(k, n)| (k, u64::from(n))));
    ri.keys().eq(items.keys()) && rf.keys().eq(fluids.keys())
}

/// 配方输入数量是否与给定数量完全相同。
pub(super) fn recipe_exact_inputs(
    r: &Recipe,
    items: &BTreeMap<u32, u64>,
    fluids: &BTreeMap<u32, u64>,
) -> bool {
    let ri = sum_amounts(r.inputs.iter().map(|&(k, n)| (k, u64::from(n))));
    let rf = sum_amounts(r.fluids.inputs.iter().map(|&(k, n)| (k, u64::from(n))));
    ri == *items && rf == *fluids
}

/// 机器进料格或输入罐里是不是已经有料。
pub(super) fn machine_has_inputs(m: &Machine) -> bool {
    !m.input.items().is_empty()
        || m.tanks_in
            .iter()
            .any(|t| t.read().unwrap_or_else(|e| e.into_inner()).amount() > 0)
}

/// 先按机器当前选定或匹配到的配方槽位顺序排罐，匹配不上再按通用分配规则找空罐/同液罐。
pub(super) fn plan_fluids(
    m: &Machine,
    recipes: &[Recipe],
    fluids: &[(u32, u32)],
) -> Result<Vec<(usize, u32, u32)>, Stall> {
    if fluids.is_empty() {
        return Ok(Vec::new());
    }
    let want_map = sum_amounts(fluids.iter().map(|&(f, n)| (f, u64::from(n))));
    let chosen = m.recipe_choice();
    let matched = recipes
        .iter()
        .find(|r| {
            chosen == Some(r.id)
                && sum_amounts(r.fluids.inputs.iter().map(|&(f, n)| (f, u64::from(n)))) == want_map
        })
        .or_else(|| {
            recipes.iter().find(|r| {
                sum_amounts(r.fluids.inputs.iter().map(|&(f, n)| (f, u64::from(n)))) == want_map
            })
        });
    if let Some(recipe) = matched {
        if m.tanks_in.len() < recipe.fluids.inputs.len() {
            return Err(Stall::Isolated);
        }
        let mut plan = Vec::with_capacity(recipe.fluids.inputs.len());
        let mut used = vec![0u32; m.tanks_in.len()];
        let mut reserved: Vec<Option<u32>> = m
            .tanks_in
            .iter()
            .map(|t| {
                t.read()
                    .unwrap_or_else(|e| e.into_inner())
                    .contents()
                    .map(|(f, _)| f)
            })
            .collect();
        for (slot, &(fid, ml)) in recipe.fluids.inputs.iter().enumerate() {
            if reserved[slot].is_some_and(|f| f != fid) {
                return Err(Stall::Busy);
            }
            let space = m.tanks_in[slot]
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .space();
            if space.saturating_sub(used[slot]) < ml {
                return Err(Stall::OutputFull);
            }
            reserved[slot] = Some(fid);
            used[slot] += ml;
            plan.push((slot, fid, ml));
        }
        return Ok(plan);
    }
    let tanks: Vec<Tank> = m
        .tanks_in
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let t = t.read().unwrap_or_else(|e| e.into_inner());
            let (fluid, amount) = t.contents().map_or((None, 0), |(f, a)| (Some(f), a));
            Tank {
                id: i as u32,
                capacity: u64::from(t.capacity()),
                fluid,
                amount: u64::from(amount),
            }
        })
        .collect();
    let batch: Vec<Amount> = fluids
        .iter()
        .map(|&(f, ml)| Amount::fluid(f, u64::from(ml)))
        .collect();
    assign_tanks(&tanks, &batch)
        .map(|rows| {
            rows.into_iter()
                .map(|(slot, f, ml)| (slot as usize, f, ml as u32))
                .collect()
        })
        .map_err(|why| match why {
            PushBlock::TankSpace { .. } => Stall::OutputFull,
            PushBlock::NoTank {
                blocker: Some(_), ..
            } => Stall::Busy,
            PushBlock::NoTank { blocker: None, .. } => Stall::Isolated,
        })
}

/// 从机器输出罐抽走至多 `want` 毫升的指定液体。
pub(super) fn collect_fluid(m: &mut Machine, fluid: u32, want: u64) -> u64 {
    let mut left = u32::try_from(want).unwrap_or(u32::MAX);
    let mut got = 0u64;
    for tank in &m.tanks_out {
        if left == 0 {
            break;
        }
        let mut t = tank.write().unwrap_or_else(|e| e.into_inner());
        if t.contents().is_some_and(|(f, _)| f == fluid) {
            if let Some((_, n)) = t.drain(left) {
                left -= n;
                got += u64::from(n);
            }
        }
    }
    got
}

/// 把机器出料格和输出罐里不属于当前批次待收清单 `keep` 的副产物、容器或余量收回库网。
/// 返回 `true` 表示库网装不下，仍有余量留在机器里待下一拍重试。
pub(super) fn reclaim_machine(
    factory: &mut Factory,
    pos: mw_world::BlockPos,
    items: &ItemRegistry,
    keep: &BTreeMap<(Medium, u32), u64>,
    vault: &mut dyn Stock,
) -> bool {
    let item_rows: Vec<(u32, u32, u32)> = factory
        .industry
        .read_machine(pos, |m| m.output.items())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(fid, count)| {
            let key = factory.industry.items().get(ItemId(fid)).key.as_str();
            let vid = items.id(key)?.0;
            Some((fid, vid, count))
        })
        .collect();
    let fluid_rows: Vec<(u32, u64)> = {
        let mut totals = BTreeMap::new();
        let raw = factory
            .industry
            .read_machine(pos, |m| {
                m.tanks_out
                    .iter()
                    .filter_map(|t| t.read().unwrap_or_else(|e| e.into_inner()).contents())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        for (fid, ml) in raw {
            if factory.industry.fluid_key(fid).is_some() {
                *totals.entry(fid).or_insert(0u64) += u64::from(ml);
            }
        }
        totals.into_iter().collect()
    };

    let mut leftover = false;
    for (fid, vid, count) in item_rows {
        let hold = keep.get(&(Medium::Item, vid)).copied().unwrap_or(0);
        let spare = u64::from(count).saturating_sub(hold);
        if spare == 0 {
            continue;
        }
        let rest = vault.insert(Medium::Item, vid, spare).rest;
        let moved = u32::try_from(spare.saturating_sub(rest)).unwrap_or(0);
        if moved > 0 {
            let _ = factory
                .industry
                .with_machine(pos, |m| m.output.extract(fid, moved));
        }
        if rest > 0 {
            leftover = true;
        }
    }
    for (fid, amount) in fluid_rows {
        let hold = keep.get(&(Medium::Fluid, fid)).copied().unwrap_or(0);
        let spare = amount.saturating_sub(hold);
        if spare == 0 {
            continue;
        }
        let rest = vault.insert(Medium::Fluid, fid, spare).rest;
        let moved = spare.saturating_sub(rest);
        if moved > 0 {
            let _ = factory
                .industry
                .with_machine(pos, |m| collect_fluid(m, fid, moved));
        }
        if rest > 0 {
            leftover = true;
        }
    }
    leftover
}
