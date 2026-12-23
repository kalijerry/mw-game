//! #2668 内甲板抛物空间/速度验收测试。无接触飞掠大环的部分在 `mw-space-walk` 的
//! `free_flight_past_ring`。
//!
//! 这一条还留在旧宿主上：读代码看，服务端给站在环上的人丢出物品时，用的是主世界里的脚底位置和
//! 朝向算出手点（`exec_craft` 取 `player_feet`），却记在环的局部坐标里（`exec_throw::payload`），
//! 与这里要求的“出手高度在脚下甲板之上一个眼高”不一致。
use mw_items::{ItemStack, PlayerInv};
use mw_mod_drops::{DropLocation, DEFAULT_DIM};
use mw_play::{default_items, Mode, RingSpinMode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;

const DT: f32 = 1.0 / 60.0;

fn open() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open(None, 2668, cfg).unwrap()
}

#[test]
fn throw_on_rotating_inner_deck_uses_ring_space_and_preserves_player_relative_vel() {
    let (items, _) = default_items().unwrap();
    let dirt = items.id("dirt").unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(dirt, 4)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let mut game = open();
    let (key, _) = game
        .spawn_habitat_test_ring(RingSpinMode::Forward { lap_seconds: 30.0 })
        .unwrap();
    game.return_to_ring_entrance(key).unwrap();
    game.frame_with(&FrameInput::default(), DT, &mut s);
    let (_, before_motion) = game.on_space_motion().unwrap();
    assert!(game.throw_held(&mut s, false));
    let ring_loc = DropLocation::in_space(DEFAULT_DIM, key.0);
    assert_eq!(game.loose_items_in(&DropLocation::overworld()).count(), 0);
    let drop_item = game
        .loose_items_in(&ring_loc)
        .next()
        .expect("应生成在大环空间内");
    assert!(
        (drop_item.pos[1] - (before_motion.pos.y + f64::from(game.player().body.eye_height) - 0.2))
            .abs()
            < 0.3
    );
    assert_eq!(drop_item.count, 1);
    assert_eq!(s.inv.inv.count(dirt), 3);
}
