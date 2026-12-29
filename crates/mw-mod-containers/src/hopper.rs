//! 漏斗：箱子和熔炉之间的自动搬运。单机与服务端只经 [`step_hoppers`] 走同一套规则。
//!
//! 漏斗本身是 5 格容器。每个周期先向出口指向的方块送一件，再从正上方的容器取一件；
//! 本周期刚到的那件要到下个周期才能再走，所以一件货一个周期最多走一格。
//! 宿主经 [`HopperWorld`] 提供方块、槽位与归属，本模块不读地形、不记时间。

use crate::crafter::CRAFTER_BLOCK;
use crate::dock::dock;
use crate::{crafter_gives, crafter_room, Memory};
use crate::{fuel_burn_ms, FURNACE_FUEL_SLOT, FURNACE_OUTPUT_SLOT};
use mw_items::{ItemRegistry, ItemStack};
use mw_runtime::{shift, Coord};
use std::collections::BTreeMap;
mod staged;
pub use staged::{
    craft_stage, hopper_stage, hopper_stage_observed, hopper_stage_observed_with_jukeboxes,
    hopper_stage_with_output, running_crafters, HopperMove,
};

/// 漏斗的格数。
pub const HOPPER_SLOTS: usize = 5;
/// 两次搬运之间的游戏毫秒数。
pub const HOPPER_PERIOD_MS: u64 = 400;

/// 漏斗各朝向的方块名，顺序为北、东、南、西、下，与贴装族的变体一致。
pub const HOPPER_BLOCKS: [&str; 5] = [
    "base:hopper",
    "base:hopper_east",
    "base:hopper_south",
    "base:hopper_west",
    "base:hopper_floor",
];

/// 漏斗能对接的普通存储方块。抽屉柜、储罐等有自己的存取规则，不对接。
const STORES: [&str; 10] = [
    "base:chest",
    "base:chest_copper",
    "base:chest_iron",
    "base:chest_t1",
    "base:chest_t2",
    "base:chest_t3",
    "base:warehouse",
    "base:chest_display",
    "base:chest_blast",
    "base:chest_vacuum",
];

/// 方块作为搬运对象的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port {
    /// 任意格可取可放（箱子、漏斗和对接口）。
    Store,
    /// 熔炉：只从输出槽取；朝下送进原料槽，横着送进燃料槽。
    Furnace,
    /// 自动合成器：按记住的配方补料（见 [`crate::crafter_room`]），取成品和放错的料。
    Crafter,
    /// 唱片机：只收单张音乐唱片，播放中禁止漏斗抽走。
    Jukebox,
}

/// 方块名对应的搬运种类；不能对接返回 `None`。
pub fn port(name: &str) -> Option<Port> {
    if matches!(name, "base:furnace" | "base:blast_furnace" | "base:smoker") {
        Some(Port::Furnace)
    } else if name == CRAFTER_BLOCK {
        Some(Port::Crafter)
    } else if name == crate::jukebox::JUKEBOX_BLOCK {
        Some(Port::Jukebox)
    } else {
        let holds = STORES.contains(&name)
            || crate::portable::is_portable_box_block(name)
            || HOPPER_BLOCKS.contains(&name)
            || crate::dispenser::is_emitter(name)
            || dock(name).is_some();
        holds.then_some(Port::Store)
    }
}

/// 漏斗出口指向的邻格偏移；不是漏斗返回 `None`。
pub fn spout(name: &str) -> Option<[i32; 3]> {
    let at = HOPPER_BLOCKS.iter().position(|n| *n == name)?;
    Some([[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0], [0, -1, 0]][at])
}

/// 宿主提供给漏斗的世界视图。
pub trait HopperWorld {
    /// 该格的方块名；区块未加载返回 `None`。
    fn block_name(&self, pos: [Coord; 3]) -> Option<&str>;
    /// 该格容器的全部槽位；没有容器返回 `None`。
    fn slots(&mut self, pos: [Coord; 3]) -> Option<Vec<Option<ItemStack>>>;
    /// 该格合成器记住的配方，默认没有。
    fn memory(&self, _pos: [Coord; 3]) -> Option<Memory> {
        None
    }
    /// 写回槽位，长度与读到的相同。
    fn set_slots(&mut self, pos: [Coord; 3], slots: Vec<Option<ItemStack>>);
    /// 放在 `hopper` 处的漏斗能否存取 `target` 处的容器（按容器锁判断）。
    fn allows(&self, hopper: [Coord; 3], target: [Coord; 3]) -> bool;
    /// 漏斗是否被信号停住，默认不停。
    fn halted(&self, _hopper: [Coord; 3]) -> bool {
        false
    }
    /// 这种物品是否只能当燃料：是的话从上方进不了熔炉原料槽，默认都不是。
    fn fuel_only(&self, _item: &str) -> bool {
        false
    }
    /// 唱片机里的唱片现在能否抽走（播放中不行）。
    fn jukebox_can_extract(&self, _pos: [Coord; 3]) -> bool {
        true
    }
}

/// 从普通容器以外的出货盘预留一件通过空位检查的成品，不能反向投料。
pub type TakeOutput<'a> =
    dyn FnMut([Coord; 3], &dyn Fn(ItemStack) -> bool) -> Option<ItemStack> + 'a;

type Fresh = BTreeMap<([Coord; 3], usize), u32>;

/// 让 `hoppers`（按给出的顺序）各搬运一个周期，返回是否搬动过东西。
pub fn step_hoppers(
    world: &mut dyn HopperWorld,
    hoppers: &[[Coord; 3]],
    items: &ItemRegistry,
) -> bool {
    step_with_output(world, hoppers, items, &mut |_, _| None)
}

fn step_with_output(
    world: &mut dyn HopperWorld,
    hoppers: &[[Coord; 3]],
    items: &ItemRegistry,
    take: &mut TakeOutput<'_>,
) -> bool {
    step_observed(world, hoppers, items, take, &mut |_| {})
}

fn step_observed(
    world: &mut dyn HopperWorld,
    hoppers: &[[Coord; 3]],
    items: &ItemRegistry,
    take: &mut TakeOutput<'_>,
    on_move: &mut dyn FnMut(HopperMove),
) -> bool {
    let mut fresh = Fresh::new();
    let mut moved = false;
    for &pos in hoppers {
        let Some(out) = world.block_name(pos).and_then(spout) else {
            continue;
        };
        if world.halted(pos) {
            continue;
        }
        let front = shift(pos, out);
        let above = [pos[0], pos[1] + 1, pos[2]];
        if let Some(item) = transfer(world, pos, (pos, front), out[1] < 0, items, &mut fresh) {
            on_move(HopperMove {
                hopper: pos,
                from: pos,
                to: front,
                item,
            });
            moved = true;
        }
        let Some(name) = world.block_name(above) else {
            continue;
        };
        if port(name).is_some() {
            if let Some(item) = transfer(world, pos, (above, pos), true, items, &mut fresh) {
                on_move(HopperMove {
                    hopper: pos,
                    from: above,
                    to: pos,
                    item,
                });
                moved = true;
            }
        } else if name != "base:air" && world.allows(pos, above) && world.allows(pos, pos) {
            let Some(mut slots) = world.slots(pos) else {
                continue;
            };
            let space = |one| room(&slots, Port::Store, true, &one, items);
            if let Some(one) = take(above, &|one| space(one).is_some()) {
                let j = space(one).expect("出货盘只预留放得下的一件");
                slots[j] = Some(one.with_count(slots[j].map_or(1, |s| s.count + 1)));
                *fresh.entry((pos, j)).or_default() += 1;
                world.set_slots(pos, slots);
                on_move(HopperMove {
                    hopper: pos,
                    from: above,
                    to: pos,
                    item: one.item,
                });
                moved = true;
            }
        }
    }
    moved
}

/// 从 `from` 搬一件到 `to`；`down` 表示从上往下送（决定进熔炉的哪个槽），成功返回物品编号。
fn transfer(
    world: &mut dyn HopperWorld,
    hopper: [Coord; 3],
    (from, to): ([Coord; 3], [Coord; 3]),
    down: bool,
    items: &ItemRegistry,
    fresh: &mut Fresh,
) -> Option<mw_items::ItemId> {
    let kind = |w: &dyn HopperWorld, p| w.block_name(p).and_then(port);
    let (Some(source), Some(target)) = (kind(world, from), kind(world, to)) else {
        return None;
    };
    if !world.allows(hopper, from) || !world.allows(hopper, to) {
        return None;
    }
    let (Some(mut a), Some(mut b)) = (world.slots(from), world.slots(to)) else {
        return None;
    };
    // 漏斗出口对着合成器时只取它缺的料，免得一种料把漏斗塞满、别的进不来。
    let feeds = spout(world.block_name(hopper).unwrap_or_default())
        .map(|out| shift(hopper, out))
        .filter(|&front| to == hopper && kind(world, front) == Some(Port::Crafter));
    let wanted = feeds.and_then(|p| Some((world.memory(p), world.slots(p)?)));
    let (source_memory, target_memory) = (world.memory(from), world.memory(to));
    // (来源格, 目标格, 目标格现有件数)。进合成器时挑最缺的那种，其余按格的先后。
    let mut best: Option<(usize, usize, u32)> = None;
    for i in 0..a.len() {
        let locked = match source {
            Port::Store => false,
            Port::Furnace => i != FURNACE_OUTPUT_SLOT as usize,
            Port::Crafter => !crafter_gives(source_memory.as_ref(), &a, i, items),
            Port::Jukebox => !world.jukebox_can_extract(from),
        };
        if locked {
            continue;
        }
        let Some(stack) = a[i] else { continue };
        if stack.count <= fresh.get(&(from, i)).copied().unwrap_or(0) {
            continue;
        }
        let target_portable = world
            .block_name(to)
            .is_some_and(crate::portable::is_portable_box_block);
        if target_portable && mw_items::storage::is_portable_box_key(&items.get(stack.item).key) {
            continue;
        }
        if target == Port::Furnace && down && world.fuel_only(&items.get(stack.item).key) {
            continue;
        }
        let short = wanted.as_ref().map(|(m, slots)| {
            let held = b.iter().flatten().any(|s| s.same_kind(&stack));
            crafter_room(m.as_ref(), slots, &stack, items).filter(|_| !held)
        });
        if short == Some(None) {
            continue;
        }
        let found = match target {
            Port::Crafter => crafter_room(target_memory.as_ref(), &b, &stack, items),
            _ => room(&b, target, down, &stack, items).map(|j| (j, 0)),
        };
        let Some((j, held)) = found else { continue };
        let held = short.flatten().map_or(held, |s| s.1);
        if best.is_none_or(|b| held < b.2) {
            best = Some((i, j, held));
        }
    }
    let (i, j, _) = best?;
    let stack = a[i]?;
    let count = b[j].map_or(0, |s| s.count) + 1;
    b[j] = Some(stack.with_count(count));
    a[i] = (stack.count > 1).then(|| stack.with_count(stack.count - 1));
    *fresh.entry((to, j)).or_default() += 1;
    world.set_slots(from, a);
    world.set_slots(to, b);
    Some(stack.item)
}

/// `slots` 里能再收一件 `stack` 的格：先补同种，再用空格。`down` 只对熔炉有意义：
/// 为真进原料槽，为假进燃料槽（不是燃料就没有格）。其他自动搬运件也按这条规则放。
/// 合成器要看记住的配方，这里总是没有格，改用 [`crate::crafter_room`]。
pub fn room(
    slots: &[Option<ItemStack>],
    kind: Port,
    down: bool,
    stack: &ItemStack,
    items: &ItemRegistry,
) -> Option<usize> {
    let fuel = FURNACE_FUEL_SLOT as usize;
    let range = match kind {
        Port::Store => 0..slots.len(),
        Port::Crafter => return None,
        Port::Jukebox => return crate::jukebox::can_insert_disc(slots, stack, items).then_some(0),
        Port::Furnace if down => 0..fuel.min(slots.len()),
        Port::Furnace => {
            fuel_burn_ms(&items.get(stack.item).key)?;
            fuel..(fuel + 1).min(slots.len())
        }
    };
    let cap = items.max_stack(stack.item);
    range
        .clone()
        .find(|&j| slots[j].is_some_and(|s| s.same_kind(stack) && s.count < cap))
        .or_else(|| range.clone().find(|&j| slots[j].is_none()))
}

#[cfg(test)]
mod tests;
