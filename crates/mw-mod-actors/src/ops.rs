//! 操作的实际执行：在台账副本上整数推进，产出事件。

use crate::{ActorEvent, ActorsRead, Op};
use mw_runtime::{ActorBook, ActorPose, ChunkPos, Par, Reject};
use std::collections::BTreeSet;

fn events(ds: Vec<mw_runtime::ActorDelta>) -> Vec<ActorEvent> {
    ds.into_iter().map(ActorEvent::from_delta).collect()
}

pub(crate) fn run_op(
    v: &dyn ActorsRead,
    book: &mut ActorBook,
    clock: &mut u64,
    op: &Op,
    par: Par<'_>,
) -> Result<Vec<ActorEvent>, Reject> {
    match op {
        Op::Spawn {
            kind,
            pos_mm,
            residency,
        } => {
            let h = v.names().handle(kind).ok_or(Reject::Missing)?;
            let mut spec = *v.specs().get(&h).ok_or(Reject::Missing)?;
            if let Some(r) = residency {
                spec.residency = *r;
            }
            let pose = ActorPose {
                pos_mm: *pos_mm,
                vel_mm_s: [0; 3],
                yaw_mdeg: 0,
            };
            let id = book.spawn(h, spec, pose, *clock);
            Ok(vec![ActorEvent::Spawned {
                id,
                kind: h.0,
                pos_mm: *pos_mm,
            }])
        }
        Op::Despawn { id } => {
            book.remove(*id).ok_or(Reject::Missing)?;
            Ok(vec![ActorEvent::Removed { id: *id }])
        }
        Op::SetPose { id, pose } => {
            book.get(*id).ok_or(Reject::Missing)?;
            Ok(book
                .set_pose(*id, *pose)
                .map(|d| vec![ActorEvent::from_delta(d)])
                .unwrap_or_default())
        }
        Op::SetNextTurn { id, next_turn_ms } => {
            if book.set_next_turn_ms(*id, *next_turn_ms) {
                Ok(Vec::new())
            } else {
                Err(Reject::Missing)
            }
        }
        Op::Step { until_ms } => {
            if *until_ms < *clock {
                return Err(Reject::Invalid("推进目标早于当前时刻"));
            }
            let ds = book.step_passive_with(*clock, *until_ms - *clock, v.seed(), v.specs(), par);
            *clock = *until_ms;
            Ok(events(ds))
        }
        Op::Park { region } => Ok(events(book.unload_chunk(*region))),
        Op::Unpark { region } => Ok(events(book.load_chunk(*region))),
        Op::Advance {
            until_ms,
            loaded_regions,
        } => {
            if *until_ms < *clock {
                return Err(Reject::Invalid("推进目标早于当前时刻"));
            }
            let loaded: BTreeSet<ChunkPos> = loaded_regions.iter().copied().collect();
            let away: BTreeSet<ChunkPos> = book
                .active()
                .map(|r| r.pose.chunk())
                .filter(|c| !loaded.contains(c))
                .collect();
            let mut out = Vec::new();
            for c in away {
                out.extend(events(book.unload_chunk(c)));
            }
            for c in &loaded {
                out.extend(events(book.load_chunk(*c)));
            }
            let ds = book.step_passive_with(*clock, *until_ms - *clock, v.seed(), v.specs(), par);
            out.extend(events(ds));
            *clock = *until_ms;
            Ok(out)
        }
    }
}
