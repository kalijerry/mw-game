//! 单机布局预设卡：从一台二级机械臂记下配方，套给另一台臂，再点一次擦卡，并拒绝一级臂。
#![cfg(feature = "factory")]

use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn frames(game: &mut VoxelGame, n: usize, dt: f32) {
    for _ in 0..n {
        game.frame(&FrameInput::default(), dt);
    }
}

fn load(game: &mut VoxelGame, p: BlockPos) {
    for _ in 0..3000 {
        game.frame(&FrameInput::default(), 0.05);
        if game.block(p).is_some() && game.stream_is_idle() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    frames(game, 5, 0.05);
}

fn aim(game: &mut VoxelGame, p: BlockPos) {
    let eye = game.player().body.pos.as_vec3() + glam::Vec3::Y * game.player().cfg.eye_height;
    let dir =
        (glam::Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5) - eye).normalize();
    game.player_mut().look.yaw = dir.x.atan2(-dir.z);
    game.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();
}

fn click_card(game: &mut VoxelGame, s: &mut Survival<'_>, p: BlockPos) {
    aim(game, p);
    let input = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    let out = game.frame_with(&input, 0.05, s);
    assert!(out.opened.is_none(), "手持预设卡点机械臂不应打开页面");
}

#[test]
fn card_copies_recipe_between_arms_and_rejects_tier_one() {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 941, cfg).unwrap();
    let f = mw_player::cell_at(game.player().body.pos);
    let base = BlockPos::new(f.x, f.y, f.z);
    let from = base.offset([2, 1, 0]);
    let to = base.offset([-2, 1, 0]);
    let t1 = base.offset([0, 1, -2]);
    load(&mut game, from);
    let arm_t2 = game.registry().lookup("base:infusion_arm_t2").unwrap();
    let arm_t1 = game.registry().lookup("base:infusion_arm_t1").unwrap();
    game.set_block(from, arm_t2);
    game.set_block(to, arm_t2);
    game.set_block(t1, arm_t1);
    frames(&mut game, 5, 0.05);

    let (items, _) = mw_play::default_items().unwrap();
    let card_id = items.id("infusion_layout_card").unwrap();
    assert_eq!(items.get(card_id).max_stack, 1);
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(card_id, 1)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };

    // 先给源机械臂切到第一种配方。
    let next = game
        .site_page_at(from)
        .unwrap()
        .actions
        .into_iter()
        .find(|a| a.key == "arm_next")
        .unwrap();
    game.site_press(from, &next).unwrap();
    frames(&mut game, 2, 0.05);
    assert_eq!(game.arm_card(from), Some((true, Some("resonance_crystal"))));
    assert_eq!(game.arm_card(to), Some((true, None)));

    // 一级臂不支持预设卡。
    click_card(&mut game, &mut s, t1);
    let stack = s.inv.held().unwrap();
    assert_eq!(s.items.entry(stack, "arm.recipe"), None);

    // 从源臂记卡。
    click_card(&mut game, &mut s, from);
    let stack = s.inv.held().unwrap();
    assert_eq!(
        s.items.entry(stack, "arm.recipe"),
        Some(b"resonance_crystal".to_vec())
    );

    // 套给目标臂。
    click_card(&mut game, &mut s, to);
    frames(&mut game, 2, 0.05);
    assert_eq!(game.arm_card(to), Some((true, Some("resonance_crystal"))));

    // 目标臂已是同一配方，再点一次擦卡。
    click_card(&mut game, &mut s, to);
    let stack = s.inv.held().unwrap();
    assert_eq!(s.items.entry(stack, "arm.recipe"), None);
}
