//! 近战够不够得着：按现在的位置、刚才的位置和挥击时看到的位置。

use super::CombatServer;
use crate::authority::recovery::Refusal;
use mw_actions::reach::block_reach;
use mw_world::Coord;

/// 触达余量：攻击者位姿与生物位姿各有一刻的滞后，比方块触达多放宽一格。
const REACH_SLACK: f32 = 1.0;

/// 脚底到脚底的距离：身高相近，免得依赖眼高常量。
pub(super) fn within_reach(feet: [f64; 3], pos_mm: [Coord; 3]) -> bool {
    distance(feet, pos_mm) <= f64::from(block_reach() + REACH_SLACK)
}

fn distance(feet: [f64; 3], pos_mm: [Coord; 3]) -> f64 {
    let gap = |k: usize| pos_mm[k] as f64 / 1_000.0 - feet[k];
    (0..3).map(|k| gap(k).powi(2)).sum::<f64>().sqrt()
}

/// 够不着时给出脚底到目标现在位置的距离与上限。
pub(super) fn too_far(feet: [f64; 3], pos_mm: [Coord; 3]) -> Refusal {
    let limit = f64::from(block_reach() + REACH_SLACK);
    Refusal::reach(distance(feet, pos_mm), limit)
}

/// 现在够得着，或刚才（玩家画面里看到它的时候）够得着。
/// `seen` 是挥击时画面里它所在的位置，只有对得上它走过的路才算。
pub(super) fn reached(
    combat: &CombatServer,
    feet: [f64; 3],
    id: u64,
    now_at: [Coord; 3],
    seen: Option<[Coord; 3]>,
) -> bool {
    within_reach(feet, now_at)
        || combat.trail.recent(id).any(|p| within_reach(feet, p))
        || seen.is_some_and(|p| within_reach(feet, p) && combat.trail.was_at(id, p))
}
