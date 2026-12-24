//! 双塔天桥的升降台：从地面一层层跳到顶层台面，再潜行回到地面。

use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos};
use mw_worldgen::FLAT_SURFACE;
use std::time::Duration;

/// 左塔塔心那一格。
const X: i32 = -52;
const Z: i32 = 0;

/// 走 `beats` 拍，每拍过真的 50 毫秒。
fn run(b: &mut Stepper, input: FrameInput, beats: u32) {
    for _ in 0..beats {
        b.frame(input);
        b.net.tick().unwrap();
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// 脚底相对地面的高度。
fn height(b: &Stepper) -> f64 {
    b.game.player().body.pos.y - FLAT_SURFACE as f64
}

/// 按一次再松开，直到高度不再变化；返回每次到达的高度。
fn ride(b: &mut Stepper, key: FrameInput) -> Vec<f64> {
    let mut stops = Vec::new();
    for _ in 0..16 {
        let before = height(b);
        run(b, key, 2);
        run(b, FrameInput::default(), 30);
        let after = height(b);
        if (after - before).abs() < 2. {
            break;
        }
        stops.push(after);
    }
    stops
}

#[test]
fn pads_reach_the_top_deck_and_come_back() {
    let dir = std::env::temp_dir().join(format!("mw-sky-lift-{}", std::process::id()));
    mw_trials::build("sky_towers", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 3,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut b = Stepper::open(&dir, cfg).unwrap();
    let ground = FLAT_SURFACE as i32;
    let pad = BlockPos::new(coord(X), coord(ground + 1), coord(Z));
    let line = format!("/tp {X} {} {Z}", ground + 2);
    b.command(line, |b| b.game.block(pad).is_some()).unwrap();
    run(&mut b, FrameInput::default(), 40);
    // 站在台子上面，不是穿过去。
    assert!(
        (height(&b) - 2.).abs() < 0.1,
        "没站在台子上：{}",
        height(&b)
    );
    let mut jump = FrameInput::default();
    jump.movement.jump = true;
    let up = ride(&mut b, jump);
    eprintln!("上行 {up:?}");
    let last = *up.last().expect("一层都没上去");
    assert!((last - 274.).abs() < 0.5, "没到顶层台面：{up:?}");
    let mut sneak = FrameInput::default();
    sneak.movement.sneak = true;
    let down = ride(&mut b, sneak);
    eprintln!("下行 {down:?}");
    assert!((height(&b) - 2.).abs() < 0.5, "没回到地面：{down:?}");
    b.close(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
