//! 提交：把已核对的差量写进掉落物状态，不可失败。

use crate::{DropCollected, DropsStage, DropsSystem};
use mw_runtime::action::Stage;

/// 提交差量（拾取者编号默认 `0`），对已核对的修订不可失败。
///
/// 委派至 [`commit_as`]；差量非空则域修订加一。
pub fn commit(sys: &mut DropsSystem, stage: DropsStage, now_ms: u64) {
    commit_as(sys, 0, stage, now_ms);
}

/// 提交差量并记录拾取者编号与拾取起点，对已核对的修订不可失败。
///
/// 差量是绝对写入：已不存在的堆、余量不小于现有件数的条目、物品表里找不到的生成都被跳过，
/// 不凭空增加物品。取走先于生成；每个取走发一个 [`DropCollected`]，下个 `tick` 发布，
/// 并写入瞬态事件环供同步层幂等消费。差量非空则域修订加一。
pub fn commit_as(sys: &mut DropsSystem, collector_id: u64, stage: DropsStage, now_ms: u64) {
    if stage.is_empty() {
        return;
    }
    if sys.drops.is_empty() {
        sys.now_ms = now_ms;
    }
    for (id, left) in stage.remaining() {
        let Some(d) = sys.drops.get(id).copied() else {
            continue;
        };
        if left >= d.count {
            continue;
        }
        let taken = sys.drops.take(id, d.count - left);
        sys.total_picked = sys.total_picked.saturating_add(u64::from(taken));
        let ev = DropCollected {
            drop_id: d.id,
            collector_id,
            from_pos: d.pos,
            item: d.item,
            count: taken,
        };
        sys.events.push_collected(now_ms, ev);
        sys.queued.push(ev);
    }
    for s in stage.spawns() {
        let Some((item, data)) = sys.stack_of(&s.key) else {
            continue;
        };
        let delay = s.delay_ms as f32 / 1000.0;
        if s.scatter {
            let max = sys.max_stack_of(item);
            match sys.outer_location() {
                Some(loc) => sys
                    .drops
                    .scatter_with_in(loc, s.pos, item, data, s.count, max, delay),
                None => sys
                    .drops
                    .scatter_with(s.pos, item, data, s.count, max, delay),
            }
        } else {
            match sys.outer_location() {
                Some(loc) => sys
                    .drops
                    .spawn_with_in(loc, s.pos, s.vel, item, data, s.count, delay),
                None => sys
                    .drops
                    .spawn_with(s.pos, s.vel, item, data, s.count, delay),
            };
        }
        sys.total_spawned = sys.total_spawned.saturating_add(u64::from(s.count));
    }
    sys.dirty = true;
    sys.rev += 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DropsSnapshot;
    use mw_runtime::System;

    #[test]
    fn commit_as_captures_collector_id_drop_id_and_origin() {
        let mut sys = DropsSystem::empty();
        let id = sys
            .drops
            .spawn([3.25, 4.5, -1.75], [0.0; 3], 7, 10, 0.0)
            .unwrap();
        let mut stage = DropsStage::default();
        stage.set_remaining(id, 6);
        commit_as(&mut sys, 42, stage, 500);

        let snap: DropsSnapshot = sys.snapshot();
        let expected = DropCollected {
            drop_id: id,
            collector_id: 42,
            from_pos: [3.25, 4.5, -1.75],
            item: 7,
            count: 4,
        };
        assert_eq!(sys.queued, vec![expected]);
        assert_eq!(snap.event_seq, 1);
        assert_eq!(snap.recent_collected, vec![(1, expected)]);
    }
}
