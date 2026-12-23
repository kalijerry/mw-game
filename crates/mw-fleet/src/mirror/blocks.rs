//! 照服务端给的方块摆好空间，登记会转的部件。
use super::{MirrorMotion, Spin, COAST};
use crate::catalog::Catalog;
use crate::fleet::{between, Berth, Fleet, State, RATE};
use crate::ground::{cell, seen_pos};
use crate::launch::bounds;
use crate::seen::{VehicleBlocks, VehicleView};
use mw_motion::Pose;
use mw_space_store::{SpaceKey, Spaces};
use mw_vehicle::{Controls, Part};
use mw_world::{BlockId, BlockPos, AIR};
use std::collections::{BTreeMap, VecDeque};

/// 空间里的方块改成服务端给的那样，没变的格子不动，画面只重建变了的地方。
pub(super) fn fill(
    spaces: &mut Spaces,
    key: SpaceKey,
    blocks: &VehicleBlocks,
    lookup: &dyn Fn(&str) -> Option<BlockId>,
) {
    let ids: Vec<BlockId> = blocks
        .names
        .iter()
        .map(|n| lookup(n).unwrap_or(AIR))
        .collect();
    let want: BTreeMap<BlockPos, BlockId> = blocks
        .cells
        .iter()
        .filter_map(|(p, i)| Some((seen_pos(*p), *ids.get(usize::from(*i))?)))
        .collect();
    if spaces.get(key).is_none() {
        let cells: Vec<_> = want.into_iter().collect();
        spaces.restore(key, &cells, Vec::new());
        return;
    }
    let Some(space) = spaces.get_mut(key) else {
        return;
    };
    for (p, _) in space.cells() {
        if !want.contains_key(&p) {
            space.set(p, AIR);
        }
    }
    for (p, id) in want {
        if space.get(p) != id {
            space.set(p, id);
        }
    }
}

/// 按新的方块登记一辆，已有的保留轮子转到哪了。
pub(super) fn moor(fleet: &mut Fleet, spaces: &Spaces, catalog: &Catalog, v: &VehicleView) {
    let key = SpaceKey(v.key);
    let Some(space) = spaces.get(key) else {
        return;
    };
    let parts = space
        .cells()
        .into_iter()
        .filter_map(|(p, id)| {
            let part = catalog.cell(id)?.part;
            matches!(part, Part::Wheel | Part::Propeller(_))
                .then(|| (v.heading.turn(cell(p)), part))
        })
        .collect();
    let old = fleet.berths.remove(&key);
    let (pose, roll, steer, old_telemetry, old_motion) = match old.map(|b| b.state) {
        Some(State::Mirrored(pose, spin)) => {
            (pose, spin.roll, spin.steer, spin.telemetry, spin.motion)
        }
        _ => (v.pose, 0.0, 0.0, None, Box::new(MirrorMotion::new())),
    };
    let spin = Spin {
        parts,
        controls: Controls::default(),
        roll,
        steer,
        telemetry: old_telemetry,
        motion: old_motion,
    };
    let berth = Berth {
        state: State::Mirrored(pose, spin),
        heading: v.heading,
        core: v.core.map(seen_pos),
        loose: false,
        bounds: bounds(space),
        before: pose,
    };
    fleet.berths.insert(key, berth);
}

/// 服务端时间 `ms` 时物理走完了第几步。
pub(super) fn step_at(ms: f64) -> u64 {
    ms.max(0.0) as u64 * RATE / 1000
}

/// 某一刻的姿态。比最早的还早就取最早的，比最新的还晚就照速度再走一点。
pub(super) fn at(samples: &VecDeque<(f64, Pose)>, clock: f64) -> Option<Pose> {
    let (last_at, last) = samples.back()?;
    if clock >= *last_at {
        let more = (clock - last_at).min(COAST) / 1000.0;
        return Some(Pose {
            at: std::array::from_fn(|i| last.at[i] + last.velocity[i] * more),
            ..*last
        });
    }
    let next = samples.iter().position(|(t, _)| *t > clock)?;
    let Some(before) = next.checked_sub(1) else {
        return Some(samples[0].1);
    };
    let ((a, from), (b, to)) = (samples[before], samples[next]);
    Some(between(&from, &to, (clock - a) / (b - a)))
}
