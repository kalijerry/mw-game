//! 靶场场景：拿着弓朝近排靶射一箭，靶上方的灯亮起。

use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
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
    let mut game = VoxelGame::open_with(&Models::default(), Some(dir.clone()), 1, cfg).unwrap();
    // 试玩页开场时按清单发东西，这里照做，只要弓和箭。
    let (items, _) = game.shared_catalog();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    for (key, count) in [("bow", 1), ("arrow_flint", 8)] {
        inv.give(&items, ItemStack::new(items.id(key).unwrap(), count));
    }
    let mut step = |game: &mut VoxelGame, input: FrameInput| {
        let mut survival = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.frame_with(&input, 1. / 60., &mut survival);
    };
    for _ in 0..240 {
        step(&mut game, FrameInput::default());
    }
    let lit = game.registry().lookup("base:signal_lamp_on").unwrap();
    let y = FLAT_SURFACE as i32 + 3;
    // 近排靶在最左边那一列。
    let lamps: Vec<BlockPos> = (-5..=-3).map(|x| BlockPos::new(x, coord(y), -8)).collect();
    let on = |game: &VoxelGame| lamps.iter().any(|&p| game.block(p) == Some(lit));
    assert!(!on(&game));
    // 转向近排靶的中间一块：出生点偏左约 28 度，平射即可。
    let turn = FrameInput {
        mouse_delta: glam::Vec2::new(-223., 0.),
        ..FrameInput::default()
    };
    step(&mut game, turn);
    let hold = FrameInput {
        use_held: true,
        ..FrameInput::default()
    };
    step(
        &mut game,
        FrameInput {
            use_pressed: true,
            ..hold
        },
    );
    for _ in 0..90 {
        step(&mut game, hold);
    }
    let mut seen = false;
    for _ in 0..90 {
        step(&mut game, FrameInput::default());
        seen |= on(&game);
    }
    assert!(seen, "灯没有亮");
    // 箭插在靶面上不走。
    let arrows: Vec<_> = game
        .actor_instances(1.0)
        .into_iter()
        .filter(|a| a.kind_name == "base:shot_arrow")
        .collect();
    assert_eq!(arrows.len(), 1, "{arrows:?}");
    let [_, y, z] = arrows[0].pos;
    assert!((z + 7.0).abs() < 0.2 && y > 65.5, "箭没插住：{arrows:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}
