//! 炮击前和命中时复核海域，并把目标船首转换到舰长的局部朝向约定。

use crate::authority::state::AuthorityState;
use mw_enemy_ship::Contact;
use mw_fleet::{Fleet, Heading};
use mw_gunnery::{Hull, Pose};
use mw_motion::Quat;
use mw_session::PlayerId;
use mw_space_store::SpaceKey;
use mw_world::{BlockPos, ChunkPos, Coord};
use std::f64::consts::FRAC_PI_2;

pub(super) fn allowed(st: &AuthorityState, player: PlayerId, at: [f64; 3]) -> bool {
    allowed_chunk(st, player, chunk(at))
}

fn chunk(at: [f64; 3]) -> ChunkPos {
    let [x, y, z] = at.map(|v| v.floor() as Coord);
    BlockPos::new(x, y, z).chunk()
}

fn allowed_chunk(st: &AuthorityState, player: PlayerId, at: ChunkPos) -> bool {
    st.grants.can_edit_player(player, at)
        && st.grants.everyone_owns(at)
        && st
            .packs
            .claims
            .as_ref()
            .is_none_or(|c| c.owner_at(at.origin()).is_none())
}

/// 船体必须完全处在许可范围内，避免炮击连带的破坏延伸到受保护的海域。
pub(in crate::authority::exec_gun) fn can_damage(
    st: &AuthorityState,
    player: PlayerId,
    hull: &dyn Hull,
    step: u64,
) -> bool {
    let (lo, hi) = hull.bounds();
    let pose = hull.pose(step);
    let mut min = [Coord::MAX; 3];
    let mut max = [Coord::MIN; 3];
    for corner in 0..8 {
        let at = std::array::from_fn(|i| {
            if corner & (1 << i) == 0 {
                f64::from(lo[i]) + 0.5
            } else {
                f64::from(hi[i]) - 0.5
            }
        });
        let at = chunk(pose.point_out(at));
        for (i, v) in [at.x, at.y, at.z].into_iter().enumerate() {
            min[i] = min[i].min(v);
            max[i] = max[i].max(v);
        }
    }
    let mut budget = 512;
    for x in min[0]..=max[0] {
        for y in min[1]..=max[1] {
            for z in min[2]..=max[2] {
                if budget == 0 || !allowed_chunk(st, player, ChunkPos::new(x, y, z)) {
                    // 大船或稀疏船体退回到真实占格，不扫描整个空包围盒。
                    let Some((_, space)) = st.decks.craft(SpaceKey(hull.id().0 as u32)) else {
                        return false;
                    };
                    let mut checked = std::collections::BTreeSet::new();
                    return space.cells().into_iter().all(|(p, _)| {
                        let c = chunk(pose.point_out([p.x, p.y, p.z].map(|n| n as f64 + 0.5)));
                        !checked.insert(c) || allowed_chunk(st, player, c)
                    });
                }
                budget -= 1;
            }
        }
    }
    true
}

/// 车队的方块格坐标可能沿任意水平轴，舰长以局部 -z 为船首。
pub(super) fn contact(fleet: &Fleet, key: SpaceKey) -> Option<Contact> {
    fleet.status(key)?;
    fleet.core(key)?;
    let (lo, hi) = fleet.bounds(key)?;
    let hi = hi.map(|v| v.saturating_add(1));
    let heading = fleet.heading(key)?;
    let pose = fleet.pose(key)?.carry(&Pose {
        turn: Quat::about([0.0, 1.0, 0.0], -f64::from(heading.code()) * FRAC_PI_2),
        ..Pose::REST
    });
    let bounds = match heading {
        Heading::North => (lo, hi),
        Heading::East => ([lo[2], lo[1], -hi[0]], [hi[2], hi[1], -lo[0]]),
        Heading::South => ([-hi[0], lo[1], -hi[2]], [-lo[0], hi[1], -lo[2]]),
        Heading::West => ([-hi[2], lo[1], lo[0]], [-lo[2], hi[1], hi[0]]),
    };
    Some(Contact { pose, bounds })
}
