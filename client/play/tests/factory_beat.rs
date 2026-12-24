//! 工厂按 50 毫秒游戏时间一拍推进：停在哪些时刻与画面帧率无关。
//! 这是旧单机宿主把画面帧攒成拍的规则，随旧单机删；步长无关见
//! `crates/mw-factory-host/tests/well_pump_steps.rs`，拆箱存档见
//! `client/glue/tests/hosted/factory/break_dest.rs` 和 `saves/break_before_save.rs`。
#![cfg(feature = "factory")]

#[allow(dead_code)]
mod common;
use common::{game_where, place_pump};
use mw_play::VoxelGame;
use mw_world::BlockPos;

fn pump_game() -> (VoxelGame, BlockPos) {
    let (mut g, _) = game_where(|f| f == Some("water"));
    let pump = place_pump(&mut g);
    (g, pump)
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
