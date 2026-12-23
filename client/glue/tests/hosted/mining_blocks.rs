//! 半砖叠成整格、拆掉拿回两块；指令放方块认短名和全名。
use super::{right_click, world};
use mw_net_glue::Stepper;
use mw_world::{BlockPos, AIR};

#[test]
fn a_second_slab_fills_the_cell_and_breaking_returns_both() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("plank_slab", 3).unwrap();
    let cell = b.at(1, 0, 0);
    let above = b.at(1, 1, 0);
    let single = b.block_id("base:plank_slab");
    let full = b.block_id("base:plank_slab:double");
    b.aim([1.5, 0.0, 0.5]);
    right_click(b, cell);
    b.until("放下半砖", |b| b.game.block(cell) == Some(single))
        .unwrap();
    // 点半砖朝上的面：叠在原格，不放到上面那一格。
    b.aim([1.5, 0.45, 0.5]);
    right_click(b, cell);
    b.until("叠成整格", |b| b.game.block(cell) == Some(full))
        .unwrap();
    b.sync(cell).unwrap();
    assert_eq!(b.game.block(above), Some(AIR));
    b.until("扣两块", |b| b.count("plank_slab") == 1).unwrap();

    b.dig([1, 0, 0]).unwrap();
    b.until("掉落出现", |b| b.game.loose_items().count() == 1)
        .unwrap();
    assert_eq!(
        b.count("plank_slab"),
        1,
        "双份半砖先掉在方块位置，不直接进背包"
    );
    let (item, count, pos) = {
        let d = b.game.loose_items().next().unwrap();
        (d.item, d.count, d.pos)
    };
    assert_eq!(item, b.items.id("plank_slab").unwrap().0);
    assert_eq!(count, 2);
    assert_eq!((pos[0], pos[2]), (cell.x as f64 + 0.5, cell.z as f64 + 0.5));
    assert!((pos[1] - (cell.y as f64 + 0.5)).abs() < 0.15);
    b.beats_until("收回背包", 100, |b| {
        b.count("plank_slab") == 3 && b.game.loose_items().count() == 0
    })
    .unwrap();
}

/// 发 `/setblock`，等方块变成 `want`，返回回执原文。
fn setblock(b: &mut Stepper, at: BlockPos, name: &str, want: mw_world::BlockId) -> String {
    b.net.replies.clear();
    let line = format!("/setblock {} {} {} {name}", at.x, at.y, at.z);
    b.command(line, |b| {
        b.game.block(at) == Some(want) && !b.net.replies.is_empty()
    })
    .unwrap();
    let (ok, message) = b.net.replies.remove(0);
    assert!(ok, "{message}");
    message
}

#[test]
fn places_a_block_by_short_or_full_name_and_can_clear_it() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let at = b.at(0, 6, 0);
    let stone = b.block_id("base:stone");
    let message = setblock(b, at, "stone", stone);
    assert!(message.ends_with("base:stone"), "{message}");
    assert_ne!(stone, AIR);
    let again = setblock(b, at, "base:stone", stone);
    assert!(again.ends_with("base:stone"), "全名同样可用：{again}");
    setblock(b, at, "air", AIR);
    assert_eq!(b.game.block(at), Some(AIR));
}
