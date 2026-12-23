//! 世界里的掉落物：挖方块、丢出、存档。

mod kit;
use kit::{cfg, settle_play as settle};
use mw_items::{ItemStack, PlayerInv};
use mw_play::default_items;
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use std::path::PathBuf;

fn total(p: &PlayerInv) -> u32 {
    p.inv.slots().iter().flatten().map(|s| s.count).sum()
}

#[test]
fn q_throws_one_and_ctrl_q_throws_the_whole_stack() {
    let (items, _) = default_items().unwrap();
    let mut game = VoxelGame::open(None, 2026, cfg()).unwrap();
    let dirt = items.id("dirt").unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(dirt, 5)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    settle(&mut game, &mut s);
    assert!(game.throw_held(&mut s, false));
    assert_eq!(total(s.inv), 4);
    assert_eq!(game.loose_items().map(|d| d.count).sum::<u32>(), 1);
    assert!(game.throw_held(&mut s, true));
    assert_eq!(total(s.inv), 0);
    assert_eq!(game.loose_items().map(|d| d.count).sum::<u32>(), 5);
    assert!(!game.throw_held(&mut s, false), "手里没东西什么也不丢");
    // 刚丢出的东西有拾取冷却，不会立刻被吸回来。
    for _ in 0..30 {
        game.frame_with(&FrameInput::default(), 0.016, &mut s);
    }
    assert_eq!(total(s.inv), 0);
}

#[test]
fn drops_on_the_ground_survive_a_save() {
    let (items, _) = default_items().unwrap();
    let d: PathBuf = std::env::temp_dir().join(format!("mw-play-drops-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let dirt = items.id("dirt").unwrap();
    {
        let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
        g.drop_item([0.5, 80.0, 0.5], ItemStack::new(dirt, 7), 64, 5.0);
        g.save().unwrap();
    }
    let g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    let got: Vec<_> = g.loose_items().map(|x| (x.item, x.count)).collect();
    assert_eq!(got, vec![(dirt.0, 7)]);
    let _ = std::fs::remove_dir_all(&d);
}
