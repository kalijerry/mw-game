//! 野蜂巢：右键收下一只蜂王和一只雄蜂，放进木蜂箱能配对产巢。

#![cfg(feature = "husbandry")]

mod kit;
use kit::{cfg, settle_200 as settle};
use mw_items::PlayerInv;
use mw_play::{Mode, PackConfig, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, AIR};

#[test]
fn a_wild_hive_gives_a_queen_and_a_drone_once() {
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        101,
        cfg(),
        Default::default(),
        PackConfig::default(),
    )
    .unwrap();
    settle(&mut g);
    let feet = g.player().body.pos;
    let at = BlockPos::new(
        feet.x.floor() as i32 + 2,
        feet.y.floor() as i32 + 1,
        feet.z.floor() as i32,
    );
    let hive = g.registry().lookup("base:wild_hive_frost").unwrap();
    g.set_block(at, hive).unwrap();
    let eye = g.player().body.pos.as_vec3() + glam::Vec3::Y * g.player().cfg.eye_height;
    let center = glam::Vec3::new(at.x as f32 + 0.5, at.y as f32 + 0.5, at.z as f32 + 0.5);
    let dir = (center - eye).normalize();
    g.player_mut().look.yaw = dir.x.atan2(-dir.z);
    g.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();

    let mut inv = PlayerInv::new();
    let items = g.chests().items().clone();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let input = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    g.frame_with(&input, 0.016, &mut s);

    assert_eq!(g.block(at), Some(AIR));
    for key in ["bee_queen", "bee_drone"] {
        let stack = inv
            .inv
            .slots()
            .iter()
            .flatten()
            .find(|s| items.get(s.item).key == key)
            .unwrap_or_else(|| panic!("背包里没有 {key}"));
        let (_, genome) = mw_mod_husbandry::bee_from_item(&items, *stack).expect("个体数据");
        assert!(!genome.is_empty());
    }
}
