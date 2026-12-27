//! 合成格无关/多余物品的安全归还与满包原位交换规划。

use super::{matches, FillError, FillPull, FillReturn, FillSource};
use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::player::HOTBAR;

pub(super) fn pull_range(
    reg: &ItemRegistry,
    slots: &mut [Option<ItemStack>],
    range: std::ops::Range<usize>,
    source: FillSource,
    item: ItemId,
    rem: &mut u32,
    pulls: &mut Vec<FillPull>,
) {
    if *rem == 0 {
        return;
    }
    let mut order: Vec<(u32, usize)> = range
        .filter_map(|i| {
            slots[i]
                .filter(|s| matches(reg, *s, item))
                .map(|s| (s.count, i))
        })
        .collect();
    order.sort_unstable();
    for (_, i) in order {
        if *rem == 0 {
            break;
        }
        if let Some(s) = slots[i] {
            let n = s.count.min(*rem);
            *rem -= n;
            slots[i] = (s.count > n).then(|| s.with_count(s.count - n));
            pulls.push(FillPull {
                source,
                slot: i,
                stack: s.with_count(n),
            });
        }
    }
}

struct PlaceCtx<'a> {
    merge_only: bool,
    max: u32,
    grid_slot: usize,
    stack: &'a mut ItemStack,
    out: &'a mut Vec<FillReturn>,
}

fn place_into(
    slots: &mut [Option<ItemStack>],
    order: impl IntoIterator<Item = usize>,
    dest_of: impl Fn(usize) -> FillSource,
    ctx: &mut PlaceCtx<'_>,
) {
    for i in order {
        if ctx.stack.count == 0 {
            break;
        }
        let moved = match slots[i] {
            Some(s) if ctx.merge_only && s.same_kind(ctx.stack) && s.count < ctx.max => {
                let m = (ctx.max - s.count).min(ctx.stack.count);
                slots[i] = Some(s.with_count(s.count + m));
                m
            }
            None if !ctx.merge_only => {
                let m = ctx.max.min(ctx.stack.count);
                slots[i] = Some(ctx.stack.with_count(m));
                m
            }
            _ => 0,
        };
        if moved > 0 {
            ctx.out.push(FillReturn {
                grid_slot: ctx.grid_slot,
                dest: dest_of(i),
                dest_slot: i,
                stack: ctx.stack.with_count(moved),
            });
            ctx.stack.count -= moved;
        }
    }
}

pub(super) fn plan_returns(
    reg: &ItemRegistry,
    inv: &mut [Option<ItemStack>],
    pack: &mut [Option<ItemStack>],
    to_return: &[(usize, ItemStack)],
) -> Result<Vec<FillReturn>, FillError> {
    let mut out = Vec::new();
    let mut unplaced = Vec::new();
    let inv_len = inv.len();
    let pack_len = pack.len();
    let split = HOTBAR.min(inv_len);
    let inv_dest = |i| {
        if i >= HOTBAR {
            FillSource::PlayerMain
        } else {
            FillSource::PlayerHotbar
        }
    };
    for &(grid_slot, mut stack) in to_return {
        let max = reg.max_stack(stack.item).max(1);
        let packable = reg.get(stack.item).expand.is_none();
        for merge_only in [true, false] {
            let mut ctx = PlaceCtx {
                merge_only,
                max,
                grid_slot,
                stack: &mut stack,
                out: &mut out,
            };
            place_into(inv, (split..inv_len).chain(0..split), inv_dest, &mut ctx);
            if packable {
                place_into(pack, 0..pack_len, |_| FillSource::PlayerPack, &mut ctx);
            }
        }
        if stack.count > 0 {
            unplaced.push(stack);
        }
    }
    if !unplaced.is_empty() {
        let need_slots = unplaced
            .iter()
            .map(|s| (s.count.div_ceil(reg.max_stack(s.item).max(1)) as usize).max(1))
            .sum::<usize>()
            .max(1);
        return Err(FillError::InventoryFull { need_slots });
    }
    Ok(out)
}
