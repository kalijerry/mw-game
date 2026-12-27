//! 双塔天桥的升降台：从地面一层层跳到顶层台面，再潜行回到地面。

use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_scene::voxel::{models::Models, parts_spec::Templates};
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos};
use mw_worldgen::FLAT_SURFACE;
use std::time::Duration;

/// 左塔塔心那一格。
const X: i32 = -52;
const Z: i32 = 0;

/// 默认材质包的造型：和正式客户端一样，台面高度按它算。
fn models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |file: &str| std::fs::read_to_string(format!("{dir}{file}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    Models::from_pack(
        &templates,
        &mw_pack_index::blocks_json(std::path::Path::new(dir)).unwrap(),
        &mw_play::conduit_group,
    )
    .unwrap()
}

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
    let mut b = Stepper::open_with(&models(), &dir, cfg).unwrap();
    let ground = FLAT_SURFACE as i32;
    let pad = BlockPos::new(coord(X), coord(ground + 1), coord(Z));
    let line = format!("/tp {X} {} {Z}", ground + 2);
    b.command(line, |b| b.game.block(pad).is_some()).unwrap();
    run(&mut b, FrameInput::default(), 40);
    // 站在台子上面，不是穿过去。
    assert!(
        (height(&b) - 1.25).abs() < 0.1,
        "没站在台子上：{}",
        height(&b)
    );
    let mut jump = FrameInput::default();
    jump.movement.jump = true;
    // 换层那一帧就站在台面上，不是先停在半空再落下去。
    b.frame(jump);
    let landed = height(&b);
    assert!(
        landed > 10. && (landed - landed.floor() - 0.25).abs() < 0.05,
        "落点不在台面上：{landed}"
    );
    run(&mut b, FrameInput::default(), 30);
    let mut up = vec![height(&b)];
    up.extend(ride(&mut b, jump));
    eprintln!("上行 {up:?}");
    let last = *up.last().expect("一层都没上去");
    assert!((last - 273.25).abs() < 0.1, "没到顶层台面：{up:?}");
    let mut sneak = FrameInput::default();
    sneak.movement.sneak = true;
    let down = ride(&mut b, sneak);
    eprintln!("下行 {down:?}");
    // 换层不是掉下去的：算成摔落的话，第一层就摔死，后面的按键都没反应。
    assert!(b.net.died.is_none(), "乘升降台摔死了：{down:?}");
    assert!((height(&b) - 1.25).abs() < 0.1, "没回到地面：{down:?}");
    b.close(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
