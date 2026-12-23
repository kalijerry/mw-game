//! 右键海绵和门铃。海绵吸走欧氏半径 4 格内的水源，满 64 块变湿海绵；门铃只出声。
use super::life_campfire::aim_block;
use crate::{right_click, world};
use mw_play::i18n::tr;
use mw_world::{BlockRegistry, AIR};

const BLOCK: [i32; 3] = [1, 0, 0];

#[test]
fn a_clicked_sponge_drinks_only_the_water_in_range() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let water = b.block_id("base:water");
    b.set(BLOCK, "base:sponge").unwrap();
    // 距离平方 1、1、16 在范围内；18 和 25 在范围外。
    let near = [[2, 0, 0], [1, 1, 0], [1, 0, 4]];
    let far = [[4, 0, 3], [1, 0, 5]];
    for p in near.into_iter().chain(far) {
        b.set(p, "base:water").unwrap();
    }
    aim_block(b, BLOCK);
    let at = b.at(1, 0, 0);
    right_click(b, at);
    for p in near {
        assert_eq!(b.game.block(b.at(p[0], p[1], p[2])), Some(AIR), "{p:?}");
    }
    for p in far {
        assert_eq!(b.game.block(b.at(p[0], p[1], p[2])), Some(water), "{p:?}");
    }
    assert_eq!(b.game.block(at), Some(b.block_id("base:sponge")), "没吸满");
}

#[test]
fn a_sponge_that_drinks_its_fill_turns_wet() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set(BLOCK, "base:sponge").unwrap();
    // 海绵上方的格子，按半径 4 的球取 64 块。
    let cells: Vec<[i32; 3]> = (1..=4)
        .flat_map(|y| (-3..=3).flat_map(move |x| (-3..=3).map(move |z| [x, y, z])))
        .filter(|&[x, y, z]| x * x + y * y + z * z <= 16)
        .take(64)
        .collect();
    assert_eq!(cells.len(), 64);
    for &[x, y, z] in &cells {
        b.set([1 + x, y, z], "base:water").unwrap();
    }
    aim_block(b, BLOCK);
    let at = b.at(1, 0, 0);
    right_click(b, at);
    assert_eq!(b.game.block(at), Some(b.block_id("base:wet_sponge")));
    for [x, y, z] in cells {
        assert_eq!(b.game.block(b.at(1 + x, y, z)), Some(AIR));
    }
}

#[test]
fn a_clicked_doorbell_chimes_and_stays() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set(BLOCK, "base:desk_bell").unwrap();
    aim_block(b, BLOCK);
    let bell = b.at(1, 0, 0);
    let ding = tr("play.utility.bell");
    assert!(!b.notices.contains(&ding));
    b.net.outcomes.clear();
    right_click(b, bell);
    assert!(b.notices.contains(&ding), "{:?}", b.notices);
    // 服务端也收下了这一声。
    assert!(!b.net.outcomes.is_empty());
    assert!(
        b.net.outcomes.values().all(Result::is_ok),
        "{:?}",
        b.net.outcomes
    );
    let id = b.game.registry().lookup("base:desk_bell");
    assert_eq!(b.game.block(bell), id);
}
