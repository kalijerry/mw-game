//! 工厂按 50 毫秒游戏时间一拍推进：停在哪些时刻、算出什么，都与画面帧率无关。
#![cfg(feature = "factory")]

mod common;
use common::{game_where, place_pump, water_in_tank};
use mw_play::{ProductionSnapshot, VoxelGame};
use mw_world::BlockPos;

/// 二分之一的整数次幂秒没有舍入，各种帧率能走到完全相同的时刻。
const RUN_SECS: f32 = 8.0;

fn pump_game() -> (VoxelGame, BlockPos) {
    let (mut g, _) = game_where(|f| f == Some("water"));
    let pump = place_pump(&mut g);
    (g, pump)
}

fn run(dt: f32) -> (ProductionSnapshot, u32) {
    let (mut g, pump) = pump_game();
    let start = g.global_time_ms();
    for _ in 0..(RUN_SECS / dt) as usize {
        g.frame(&Default::default(), dt);
    }
    assert_eq!(g.global_time_ms() - start, (RUN_SECS * 1000.0) as u64);
    let water = water_in_tank(&mut g, pump);
    (g.production_snapshot(), water)
}

#[test]
fn the_factory_only_stops_on_beats() {
    let (mut g, _) = pump_game();
    // 摆放时的零时长帧停在原处，先走过第一个拍点。
    g.frame(&Default::default(), 0.0625);
    let mut seen = Vec::new();
    for _ in 0..64 {
        g.frame(&Default::default(), 1.0 / 64.0);
        let s = g.production_snapshot();
        assert_eq!(s.fields.now_ms % 50, 0, "两拍之间工厂不动");
        assert!(s.now_ms - s.fields.now_ms < 50, "最多落后一拍");
        seen.push(s.fields.now_ms);
    }
    seen.dedup();
    assert!(
        seen.windows(2).all(|w| w[1] - w[0] == 50),
        "每拍都停：{seen:?}"
    );
}

#[test]
fn the_frame_rate_does_not_change_what_the_factory_makes() {
    let slow = run(1.0 / 16.0);
    assert!(slow.1 > 0, "抽水机要真的出水");
    for dt in [1.0 / 32.0, 1.0 / 128.0] {
        assert_eq!(run(dt), slow, "帧长 {dt} 秒");
    }
}
