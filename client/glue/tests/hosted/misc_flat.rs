//! 超平坦台架：地表固定在出生点那一层，旧单机按超平坦写的场景原样摆得下。
use super::World;
use mw_net_glue::Stepper;
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_stream::StreamConfig;

/// 爆炸和远处场地要看得更远。
pub(super) fn wide() -> StreamConfig {
    StreamConfig {
        radius_h: 3,
        radius_v: 2,
        threads: 2,
        ..Default::default()
    }
}

/// 按种子建超平坦世界，人落稳。相对坐标 y=0 是地表最高实心层。
pub(super) fn flat(seed: i64) -> World {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(seed)
    };
    create_world_with(&dir, &spec).unwrap();
    let mut bench = Stepper::open(&dir, wide()).unwrap();
    bench.beats(20).unwrap();
    World {
        bench,
        dir,
        _tmp: tmp,
    }
}

/// 等相对坐标这一格到手。
pub(super) fn loaded(b: &mut Stepper, [x, y, z]: [i32; 3]) {
    let pos = b.at(x, y, z);
    b.until("场地载入", |b| b.game.block(pos).is_some())
        .unwrap();
}
