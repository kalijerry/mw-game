//! 提交：把已核对的差量写进状态，不可失败。

use crate::{DropCollected, DropsStage, DropsSystem};
use mw_runtime::action::Stage;

/// 提交差量，对已核对的修订不可失败。
///
/// 先写既有掉落物的件数（只减不增，已不存在的编号跳过），每个减少的堆放一条
/// [`DropCollected`] 进待发队列，下个 `tick` 再发出；然后按生成顺序创建新堆，
/// 编号依次取下一个未用编号，所以相同输入得到相同编号。非空差量使域内修订加一。
pub fn commit(state: &mut DropsSystem, stage: DropsStage, now_ms: u64) {
    if stage.is_empty() {
        return;
    }
    if state.drops.is_empty() {
        state.now_ms = now_ms;
    }
    for (id, left) in stage.counts {
        let Some(d) = state.drops.get(id).filter(|d| left < d.count) else {
            continue;
        };
        let (item, taken) = (d.item, d.count - left);
        state.drops.set_count(id, left);
        state.total_picked = state.total_picked.saturating_add(u64::from(taken));
        state.queued.push(DropCollected { item, count: taken });
    }
    for s in stage.spawns {
        let data = s.key.data.clone();
        let spawned = state.drops.spawn_keyed(
            s.pos,
            s.vel,
            (s.item, &s.key.item, &data),
            s.count,
            s.delay_ms as f32 / 1000.0,
        );
        if spawned.is_some() {
            state.total_spawned = state.total_spawned.saturating_add(u64::from(s.count));
        }
    }
    state.rev = state.rev.saturating_add(1);
    state.dirty = true;
}
