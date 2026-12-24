//! 单机宿主执行生物域操作：原地执行，返回这次产生的生命周期事件。

use mw_mod_actors::{execute, ActorEvent, ActorsRead, ActorsState, Intent, Op};
use mw_runtime::{ActorDelta, Reject};

/// 在生物域状态上原地执行一个操作。单机没有“下一刻发出”的订阅方，
/// 事件只经返回值交给调用方。被拒绝时状态不变。
pub(crate) fn run(state: &mut ActorsState, op: Op) -> Result<Vec<ActorEvent>, Reject> {
    execute(state, &Intent::new(op))
}

/// 把事件还原成增量。生成与移动的记录取提交后的台账，同批里先生成再移动的个体两条都带终点位姿。
pub(crate) fn deltas(state: &ActorsState, events: &[ActorEvent]) -> Vec<ActorDelta> {
    events
        .iter()
        .filter_map(|e| match *e {
            ActorEvent::Spawned { id, .. } => state.book().get(id).map(|r| ActorDelta::Spawned(*r)),
            ActorEvent::Moved { id, .. } => state
                .book()
                .get(id)
                .map(|r| ActorDelta::Moved { id, pose: r.pose }),
            ActorEvent::Removed { id } => Some(ActorDelta::Removed { id }),
        })
        .collect()
}
