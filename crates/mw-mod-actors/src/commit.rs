//! 提交：把已核对的差量写进状态，不可失败；以及单个操作的原地执行。

use crate::ops::{run_op, Rules};
use crate::{ActorEvent, ActorsDomain, ActorsStage, ActorsState, Intent};
use mw_runtime::{Domain, Reject};
use std::collections::BTreeSet;

/// 提交差量：台账与时钟取绝对值，域修订加一，事件涉及的实体修订各加一，
/// 事件入队等待下一刻发出。空差量不改任何东西。
///
/// 重放保护由修订核对负责；同一差量重复提交内容相同，但修订会再加一。
pub fn commit(state: &mut ActorsState, stage: ActorsStage) {
    let Some((book, clock)) = stage.after else {
        return;
    };
    state.book = book;
    state.clock_ms = clock;
    bump(state, &stage.events);
    state.pending.extend(stage.events);
}

/// 核对并立即执行单个操作，直接改台账，不复制。给每个操作单独提交的宿主用：
/// 逐只摆放时，代价只与这一只有关，不随总数增长。
///
/// 状态与修订的变化同“`check`、`apply`、[`commit`]”三步；事件只经返回值交出，不入队。
/// 被拒绝时状态不变。
pub fn execute(state: &mut ActorsState, intent: &Intent) -> Result<Vec<ActorEvent>, Reject> {
    let checked = ActorsDomain::check(&*state, intent)?;
    let rules = Rules {
        names: &state.names,
        specs: &state.specs,
        seed: state.seed,
    };
    let events = run_op(&rules, &mut state.book, &mut state.clock_ms, &checked.plan)?;
    bump(state, &events);
    Ok(events)
}

/// 域修订加一，事件涉及的实体修订各加一，同一实体只加一次。
fn bump(state: &mut ActorsState, events: &[ActorEvent]) {
    state.rev += 1;
    if let [only] = events {
        *state.entity_revs.entry(only.id()).or_insert(0) += 1;
        return;
    }
    let ids: BTreeSet<u64> = events.iter().map(|e| e.id()).collect();
    for id in ids {
        *state.entity_revs.entry(id).or_insert(0) += 1;
    }
}
