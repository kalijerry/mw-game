//! 右键遗迹用例共用：种子 2026 离原点最近那座遗迹里的位置。
//!
//! 坐标、箱内物品、矿床位置都由 `mw-ruins` 的生成规则（旧单机同一份）对这个种子算出：
//! 遗迹中心 x=-31 z=-452，地表 66。
use super::life_campfire::aim_block;
use crate::{view, World};
use mw_net_glue::Stepper;
use mw_play::Mode;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, Coord, AIR};

/// 种子 2026 的新世界。遗迹在地表下二十多格，竖向视距要够。
pub(super) fn ruin_world() -> World {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, 2026).unwrap();
    let cfg = StreamConfig {
        radius_v: 4,
        ..view()
    };
    World {
        bench: Stepper::open(&dir, cfg).unwrap(),
        dir,
        _tmp: tmp,
    }
}

/// 走到世界里 `at` 那一格旁边站稳，准星对准它。
pub(super) fn visit(b: &mut Stepper, at: [Coord; 3], block: &str) -> BlockPos {
    let target = BlockPos::new(at[0], at[1], at[2]);
    crate::creative(b);
    tp(b, [at[0], 70, at[2]]);
    b.until("遗迹区块到手", |b| b.game.block(target).is_some())
        .unwrap();
    assert_eq!(b.game.block(target), Some(b.block_id(block)), "{at:?}");
    let stand = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]]
        .into_iter()
        .map(|d| target.offset(d))
        .find(|p| {
            let cell = |dy| b.game.block(p.offset([0, dy, 0]));
            cell(0) == Some(AIR) && cell(1) == Some(AIR) && cell(-1) != Some(AIR)
        })
        .expect("旁边有能站的地方");
    tp(b, [stand.x, stand.y, stand.z]);
    b.command("/gamemode survival".into(), |_| true).unwrap();
    b.mode = Mode::Survival;
    b.beats(10).unwrap();
    let origin = b.at(0, 0, 0);
    let rel = [
        (target.x - origin.x) as i32,
        (target.y - origin.y) as i32,
        (target.z - origin.z) as i32,
    ];
    aim_block(b, rel);
    target
}

/// 传送到 `at` 那一格中心，等客户端到位。
pub(super) fn tp(b: &mut Stepper, at: [Coord; 3]) {
    let [x, y, z] = at;
    let (fx, fz) = (x as f64 + 0.5, z as f64 + 0.5);
    b.command(format!("/tp {fx} {y} {fz}"), |b| {
        let p = b.game.player().body.pos;
        (p.x as f64 - fx).abs() < 0.1 && (p.z as f64 - fz).abs() < 0.1
    })
    .unwrap();
    b.beats(10).unwrap();
}
