//! 双塔天桥的升降台：从地面一层层跳到顶层台面，再潜行回到地面。

use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_scene::voxel::{models::Models, parts_spec::Templates};
use mw_stream::StreamConfig;
use mw_worldgen::FLAT_SURFACE;
use std::time::Duration;

/// 左塔的塔心那一格。
const COLUMN: [i32; 2] = [-52, 0];

/// 默认材质包的造型：台子踩起来多高按它算，没有造型的方块当整格。
fn models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |file: &str| std::fs::read_to_string(format!("{dir}{file}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    Models::from_pack(&templates, &read("blocks.json"), &mw_play::conduit_group).unwrap()
}

/// 走 `beats` 拍。服务端按墙钟核对走路，一拍要真的过这么久。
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
        // 一帧和一个物理步一样长，偶尔有一帧不走物理步：最多按两帧，动了就松开。
        for _ in 0..2 {
            run(b, key, 1);
            if (height(b) - before).abs() > 0.1 {
                break;
            }
        }
        run(b, FrameInput::default(), 24);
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
    let mut b = Stepper::open_with(&models(), &dir, cfg).unwrap();
    let [x, z] = COLUMN.map(|v| f64::from(v) + 0.5);
    b.net
        .server_command(format!("/tp {x} {} {z}", FLAT_SURFACE as f64 + 1.5));
    b.until("站到升降台上", |b| {
        let at = b.game.player().body.pos;
        (at.x - x).abs() < 0.1 && b.game.player().body.on_ground
    })
    .unwrap();
    run(&mut b, FrameInput::default(), 40);
    // 台面高四分之一格，人站在台面上，不落到台子脚下。
    let start = height(&b);
    assert!((start - 1.25).abs() < 0.05, "没站在台面上：{start}");
    let mut jump = FrameInput::default();
    jump.movement.jump = true;
    let up = ride(&mut b, jump);
    println!("上行 {up:?}");
    let last = *up.last().expect("一层都没上去");
    assert!((last - 273.25).abs() < 0.05, "没到顶层台面：{up:?}");
    let mut sneak = FrameInput::default();
    sneak.movement.sneak = true;
    let down = ride(&mut b, sneak);
    println!("下行 {down:?}");
    assert!((height(&b) - 1.25).abs() < 0.05, "没回到地面：{down:?}");
    b.close(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
