//! 靶场场景：拿着弓朝近排靶射一箭，靶上方的灯亮起。

use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos, BlockRegistry};
use mw_worldgen::FLAT_SURFACE;

#[test]
fn a_bow_shot_lights_the_lamp_over_a_target() {
    let dir = std::env::temp_dir().join(format!("mw-trial-archery-{}", std::process::id()));
    mw_trials::build("archery", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut bench = Stepper::open(&dir, cfg).unwrap();
    // 试玩页开场时按清单发东西，这里照做，只要弓和箭。
    bench.hold("arrow_flint", 8).unwrap();
    bench.hold("bow", 1).unwrap();
    bench.beats(80).unwrap();
    let lit = bench.game.registry().lookup("base:signal_lamp_on").unwrap();
    let y = FLAT_SURFACE as i32 + 3;
    // 近排靶在最左边那一列。
    let lamps: Vec<BlockPos> = (-5..=-3).map(|x| BlockPos::new(x, coord(y), -8)).collect();
    let on = |b: &Stepper| lamps.iter().any(|&p| b.game.block(p) == Some(lit));
    assert!(!on(&bench));
    // 转向近排靶的中间一块：出生点偏左约 28 度，平射即可。
    bench.frame(FrameInput {
        mouse_delta: glam::Vec2::new(-223., 0.),
        ..FrameInput::default()
    });
    // 按住右键拉满弓再松开。
    for i in 0..91 {
        bench.frame(FrameInput {
            use_pressed: i == 0,
            use_held: true,
            ..FrameInput::default()
        });
    }
    let mut seen = false;
    for _ in 0..30 {
        bench.beats(1).unwrap();
        seen |= on(&bench);
    }
    assert!(seen, "灯没有亮");
    // 箭插在靶面上不走。生物画面按墙钟轮询，比拍子晚到，等它送到。
    let arrows = |b: &Stepper| {
        let mut all = b.game.actor_instances(1.0);
        all.retain(|a| a.kind_name == "base:shot_arrow");
        all
    };
    bench
        .until("箭出现在画面上", |b| !arrows(b).is_empty())
        .unwrap();
    let arrows = arrows(&bench);
    assert_eq!(arrows.len(), 1, "{arrows:?}");
    let [_, y, z] = arrows[0].pos;
    assert!((z + 7.0).abs() < 0.2 && y > 65.5, "箭没插住：{arrows:?}");
    bench.close(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
