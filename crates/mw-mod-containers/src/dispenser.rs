//! 六向发射器与投掷器容器规则：9 格窗口、朝向解析、精确推入 1 件与槽位消耗/替换差量。
//!
//! 本模块不读地形、不写世界、不读墙钟；宿主负责按信号上升沿调用并原子提交暂存差量。

use crate::hopper::{room, Port};
use crate::{Chest, Containers, ContainersStage, Write};
use mw_items::ItemStack;
use mw_runtime::action::ResKey;
use mw_runtime::Coord;

/// 发射器与投掷器容器的格数（3×3）。
pub const EMITTER_SLOTS: usize = 9;

/// 发射器各朝向的方块全名，顺序与 `StateKind::Facing6` 一致（北、东、南、西、上、下）。
pub const DISPENSER_BLOCKS: [&str; 6] = [
    "base:dispenser",
    "base:dispenser:east",
    "base:dispenser:south",
    "base:dispenser:west",
    "base:dispenser:up",
    "base:dispenser:down",
];

/// 投掷器各朝向的方块全名，顺序与 `StateKind::Facing6` 一致（北、东、南、西、上、下）。
pub const DROPPER_BLOCKS: [&str; 6] = [
    "base:dropper",
    "base:dropper:east",
    "base:dropper:south",
    "base:dropper:west",
    "base:dropper:up",
    "base:dropper:down",
];

const FACING6_OFFSETS: [[i32; 3]; 6] = [
    [0, 0, -1],
    [1, 0, 0],
    [0, 0, 1],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
];

/// 判断方块名是否为发射器的任意朝向变体。
pub fn is_dispenser(name: &str) -> bool {
    DISPENSER_BLOCKS.contains(&name)
}

/// 判断方块名是否为投掷器的任意朝向变体。
pub fn is_dropper(name: &str) -> bool {
    DROPPER_BLOCKS.contains(&name)
}

/// 判断方块名是否为发射器或投掷器的任意朝向变体。
pub fn is_emitter(name: &str) -> bool {
    is_dispenser(name) || is_dropper(name)
}

/// 返回发射器或投掷器正面朝向的单格偏移；不是这两类方块时返回 `None`。
pub fn facing_offset(name: &str) -> Option<[i32; 3]> {
    let idx = DISPENSER_BLOCKS
        .iter()
        .position(|&n| n == name)
        .or_else(|| DROPPER_BLOCKS.iter().position(|&n| n == name))?;
    Some(FACING6_OFFSETS[idx])
}

/// 读取容器各格物品数量，用于轮询游标选槽。
pub fn slot_counts(chest: &Chest) -> Vec<u32> {
    chest
        .slots()
        .iter()
        .map(|s| s.map_or(0, |stack| stack.count))
        .collect()
}

fn write_image(chest: &Chest, slots: &[Option<ItemStack>]) -> Write {
    Write::Image(
        slots
            .iter()
            .map(|s| s.map(|stack| (chest.key_of(&stack), stack.count)))
            .collect(),
    )
}

/// 从 `pos` 的 `slot_idx` 格扣减 1 件物品，返回被扣减的物品与暂存差量。
pub fn take_one_stage(
    state: &Containers,
    pos: [Coord; 3],
    slot_idx: usize,
) -> Option<(ItemStack, ContainersStage)> {
    let chest = state.get(pos)?;
    let mut slots = chest.slots().to_vec();
    let stack = slots.get(slot_idx).copied().flatten()?;
    if stack.count == 0 {
        return None;
    }
    slots[slot_idx] = (stack.count > 1).then(|| stack.with_count(stack.count - 1));
    let mut stage = ContainersStage::default();
    stage.put(pos, write_image(chest, &slots));
    Some((stack.with_count(1), stage))
}

/// 将 `pos` 的 `slot_idx` 格消耗 1 件并尽量回填 1 件 `replacement_key`；
/// 若原格剩余 > 1 且容器内没有空位容纳回填物，返回需吐出到世界的 `ResKey`（不丢件）。
pub fn replace_one_stage(
    state: &Containers,
    pos: [Coord; 3],
    slot_idx: usize,
    replacement_key: &str,
) -> Option<(ContainersStage, Option<ResKey>)> {
    replace_one_res_stage(state, pos, slot_idx, &ResKey::plain(replacement_key))
}

/// 同 [`replace_one_stage`]，但保留回填物的完整 [`ResKey`] 附加数据（例如药水载荷）。
pub fn replace_one_res_stage(
    state: &Containers,
    pos: [Coord; 3],
    slot_idx: usize,
    replacement: &ResKey,
) -> Option<(ContainersStage, Option<ResKey>)> {
    let chest = state.get(pos)?;
    let items = state.items();
    let mut slots = chest.slots().to_vec();
    let stack = slots.get(slot_idx).copied().flatten()?;
    if stack.count == 0 {
        return None;
    }
    let back_stack = state.stack_of(replacement, 1)?;
    slots[slot_idx] = (stack.count > 1).then(|| stack.with_count(stack.count - 1));
    let spill = match room(&slots, Port::Store, false, &back_stack, items) {
        Some(j) => {
            let next = slots[j].map_or(1, |s| s.count + 1);
            slots[j] = Some(back_stack.with_count(next));
            None
        }
        None => Some(replacement.clone()),
    };
    let mut stage = ContainersStage::default();
    stage.put(pos, write_image(chest, &slots));
    Some((stage, spill))
}

/// 投掷器向 `target` 处容器精确推入 `pos[slot_idx]` 的 1 件物品。
///
/// 目标未授权（容器锁）或目标放不下时返回 `None`，不扣减源格物品。
pub fn dropper_push_stage(
    state: &Containers,
    pos: [Coord; 3],
    target: [Coord; 3],
    slot_idx: usize,
    target_kind: Port,
    down: bool,
) -> Option<ContainersStage> {
    let owner = state.locks.get(pos).map_or(0, |a| a.owner());
    if !state.locks.allows(target, owner) {
        return None;
    }
    let src = state.get(pos)?;
    let dst = state.get(target)?;
    let mut src_slots = src.slots().to_vec();
    let mut dst_slots = dst.slots().to_vec();
    let stack = src_slots.get(slot_idx).copied().flatten()?;
    if stack.count == 0 {
        return None;
    }
    let items = state.items();
    let dest_idx = room(&dst_slots, target_kind, down, &stack, items)?;
    src_slots[slot_idx] = (stack.count > 1).then(|| stack.with_count(stack.count - 1));
    let next_count = dst_slots[dest_idx].map_or(0, |s| s.count) + 1;
    dst_slots[dest_idx] = Some(stack.with_count(next_count));
    let mut stage = ContainersStage::default();
    stage.put(pos, write_image(src, &src_slots));
    stage.put(target, write_image(dst, &dst_slots));
    Some(stage)
}

#[cfg(test)]
mod tests;
