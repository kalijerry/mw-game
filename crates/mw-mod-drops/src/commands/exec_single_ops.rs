//! 从 `commands` 拆出：`exec_single`、`check_stage`。

use super::*;

pub(super) fn exec_single(
    sys: &mut DropsSystem,
    now_ms: u64,
    text: &str,
) -> Result<Vec<u8>, String> {
    let mut parts = text.split_ascii_whitespace();
    let op = parts.next().ok_or("掉落物命令不能为空")?;
    match op {
        "spawn" => {
            let (pos, vel) = (parse_pos(&mut parts)?, parse_vel(&mut parts)?);
            let (item, count, delay_ms): (u32, u32, u32) = (
                next_num(&mut parts, "item")?,
                next_num(&mut parts, "count")?,
                next_num(&mut parts, "delay_ms")?,
            );
            ensure_end(&mut parts)?;
            if count == 0 {
                return Err("掉落物数量必须大于 0".into());
            }
            if sys.drops.is_empty() {
                sys.now_ms = now_ms;
            }
            let delay = delay_ms as f32 / 1000.0;
            let id = match sys.outer_location() {
                Some(loc) => sys
                    .drops
                    .spawn_with_in(loc, pos, vel, item, 0, count, delay),
                None => sys.drops.spawn(pos, vel, item, count, delay),
            }
            .ok_or("掉落物生成失败或场内数量已达上限")?;
            sys.total_spawned += u64::from(count);
            sys.dirty = true;
            Ok(id.to_le_bytes().to_vec())
        }
        "spawn_in" => {
            let (pos, vel) = (parse_pos(&mut parts)?, parse_vel(&mut parts)?);
            let (item, count, delay_ms): (u32, u32, u32) = (
                next_num(&mut parts, "item")?,
                next_num(&mut parts, "count")?,
                next_num(&mut parts, "delay_ms")?,
            );
            let (dim, space, frame) = parse_loc(&mut parts)?;
            if count == 0 {
                return Err("掉落物数量或空间标识非法".into());
            }
            if sys.drops.is_empty() {
                sys.now_ms = now_ms;
            }
            let loc = mw_drops::DropLocation::with_frame(dim, space, frame);
            let id = sys
                .drops
                .spawn_with_in(loc, pos, vel, item, 0, count, delay_ms as f32 / 1000.0)
                .ok_or("掉落物生成失败或场内数量已达上限")?;
            sys.total_spawned += u64::from(count);
            sys.dirty = true;
            Ok(id.to_le_bytes().to_vec())
        }
        "move_loc" => {
            let id: u64 = next_num(&mut parts, "id")?;
            let (pos, vel) = (parse_pos(&mut parts)?, parse_vel(&mut parts)?);
            let (dim, space, frame) = parse_loc(&mut parts)?;
            let loc = mw_drops::DropLocation::with_frame(dim, space, frame);
            if !sys.drops.transfer_to(id, loc, pos, vel) {
                return Err(format!("掉落物 {id} 不存在"));
            }
            sys.dirty = true;
            Ok(id.to_le_bytes().to_vec())
        }
        "scatter" => {
            let pos = parse_pos(&mut parts)?;
            let item: u32 = next_num(&mut parts, "item")?;
            let count: u32 = next_num(&mut parts, "count")?;
            let delay_ms: u32 = next_num(&mut parts, "delay_ms")?;
            ensure_end(&mut parts)?;
            if count == 0 {
                return Err("撒落数量必须大于 0".into());
            }
            if count.div_ceil(sys.max_stack) as usize > sys.drops.params.cap {
                return Err("单次散落超出容量".into());
            }
            if sys.drops.is_empty() {
                sys.now_ms = now_ms;
            }
            let delay = delay_ms as f32 / 1000.0;
            match sys.outer_location() {
                Some(loc) => {
                    sys.drops
                        .scatter_with_in(loc, pos, item, 0, count, sys.max_stack, delay)
                }
                None => sys.drops.scatter(pos, item, count, sys.max_stack, delay),
            }
            let spawned = count;
            if spawned > 0 {
                sys.total_spawned += u64::from(spawned);
                sys.dirty = true;
            }
            Ok(spawned.to_le_bytes().to_vec())
        }
        "collect" => {
            let pos = parse_pos(&mut parts)?;
            let max_take: u32 = next_num(&mut parts, "max_take")?;
            ensure_end(&mut parts)?;
            if max_take == 0 {
                return Err("拾取上限必须大于 0".into());
            }
            let pickup_r = f64::from(sys.drops.params.pickup_radius);
            let mut preview_rem = max_take;
            let mut collected = Vec::new();
            for d in sys.drops.iter() {
                if preview_rem == 0 {
                    break;
                }
                if !sys.drops.is_overworld(d.id) || d.delay > 0.0 {
                    continue;
                }
                let dx = pos[0] - d.pos[0];
                let dy = pos[1] - d.pos[1];
                let dz = pos[2] - d.pos[2];
                if (dx * dx + dy * dy + dz * dz).sqrt() <= pickup_r {
                    let take = d.count.min(preview_rem);
                    if take > 0 {
                        preview_rem -= take;
                        collected.push(DropCollected {
                            drop_id: d.id,
                            collector_id: 0,
                            from_pos: d.pos,
                            item: d.item,
                            count: take,
                        });
                    }
                }
            }
            let mut remaining = max_take;
            let picked = sys.drops.collect(pos, 0.05, &mut |_, count| {
                let take = count.min(remaining);
                remaining -= take;
                count - take
            });
            debug_assert_eq!(collected.len(), picked.len());
            let taken_total = max_take - remaining;
            if taken_total > 0 {
                sys.total_picked += u64::from(taken_total);
                sys.dirty = true;
            }
            for ev in collected {
                sys.events.push_collected(now_ms, ev);
                sys.queued.push(ev);
            }
            Ok(taken_total.to_le_bytes().to_vec())
        }
        _ => Err(format!("未知掉落物命令：{op}")),
    }
}

/// 提交前逐项核对差量，任何一项不成立都不改状态：取走的堆须存在且余量不大于现有件数，
/// 生成的物品须在物品表里，堆数不得超过剩余容量。
pub(crate) fn check_stage(sys: &DropsSystem, stage: &DropsStage) -> Result<(), String> {
    for (id, left) in stage.remaining() {
        let d = sys
            .drops
            .get(id)
            .ok_or_else(|| format!("掉落物 {id} 不存在"))?;
        if left > d.count {
            return Err(format!("掉落物 {id} 的余量 {left} 大于现有 {}", d.count));
        }
    }
    let room = sys.drops.params.cap.saturating_sub(sys.drops.len());
    if stage.piles() as usize > room {
        return Err("地面掉落已满".into());
    }
    for s in stage.spawns() {
        sys.stack_of(&s.key)
            .ok_or_else(|| format!("物品 {} 未登记", s.key.item))?;
    }
    Ok(())
}
