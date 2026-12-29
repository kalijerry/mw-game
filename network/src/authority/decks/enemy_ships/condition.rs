//! 从车队实时状态与剩余方块汇总敌舰的受损概况 `Condition`。

use super::blueprints::EnemyBlueprint;
use mw_enemy_ship::Condition;
use mw_fleet::{Catalog, Fleet, ENGINE, PROPELLER};
use mw_space_store::{Space, SpaceKey};

/// 干舷低于该阈值（格）视为没顶沉没。
const SUNK_FREEBOARD: f32 = -1.0;

/// 汇总本舰进水、剩余动力和左右舷损毁程度，供舰长决策。
pub(super) fn measure(
    fleet: &Fleet,
    catalog: &Catalog,
    key: SpaceKey,
    space: &Space,
    bp: &EnemyBlueprint,
    abandoned: bool,
) -> Condition {
    let mut engines = 0usize;
    let mut props = 0usize;
    let mut port = 0usize;
    let mut starboard = 0usize;
    for (p, block) in space.cells() {
        if catalog.is(block, ENGINE) {
            engines += 1;
        }
        if catalog.is(block, PROPELLER) {
            props += 1;
        }
        if p.x < 0 {
            port += 1;
        } else if p.x > 0 {
            starboard += 1;
        }
    }
    let ratio = |now: usize, init: usize| -> f64 {
        if init == 0 {
            1.0
        } else {
            (now as f64 / init as f64).clamp(0.0, 1.0)
        }
    };
    let core_alive = fleet.core(key).is_some();
    let status = fleet.status(key);
    let mut flooding = status
        .as_ref()
        .map_or(0.0, |s| f64::from(s.telemetry.flood_pct.clamp(0.0, 1.0)));
    if let Some(s) = &status {
        if s.telemetry.freeboard < SUNK_FREEBOARD {
            flooding = 1.0;
        } else if s.telemetry.capsize_warn && flooding < 0.85 {
            flooding = 0.85;
        }
    }
    if abandoned || !core_alive {
        flooding = 1.0;
    }
    let mobility = if abandoned || !core_alive {
        0.0
    } else {
        ratio(engines, bp.engines_init).min(ratio(props, bp.props_init))
    };
    Condition {
        flooding,
        mobility,
        port: 1.0 - ratio(port, bp.port_init),
        starboard: 1.0 - ratio(starboard, bp.starboard_init),
    }
}
