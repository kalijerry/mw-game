//! 世界里的掉落物：满包时落地、丢出后再拾取。
use crate::{look_down, world};
use super::throws::throw;
use mw_net_glue::Stepper;

/// 地上某种物品的总数。
fn ground(b: &Stepper, key: &str) -> u32 {
    let id = b.items.id(key).expect(key);
    let drops = b.game.loose_items().filter(|d| d.item == id.0);
    drops.map(|d| d.count).sum()
}

#[test]
fn a_full_backpack_still_digs_and_the_drop_stays_on_the_ground() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set([0, -1, 0], "base:dirt").unwrap();
    let slots = (b.inv.inv.len() + b.inv.pack.len()) as u32;
    b.command(format!("/give iron_pick {slots}"), |b| {
        b.count("iron_pick") == slots
    })
    .unwrap();
    look_down(b);
    b.dig([0, -1, 0]).unwrap();
    b.beats_until("挖下的方块落在地上", 100, |b| {
        ground(b, "dirt") == 1
    })
    .unwrap();
    b.beats(40).unwrap();
    assert_eq!((b.count("iron_pick"), b.count("dirt")), (slots, 0));
    assert_eq!(ground(b, "dirt"), 1, "背包是满的，什么也没进去");
}

#[test]
fn a_thrown_item_can_be_picked_up_again_after_the_cooldown() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("dirt", 3).unwrap();
    look_down(b);
    let slot = b.inv.selected as u8;
    throw(b, slot, 3).unwrap();
    b.until("丢在地上", |b| ground(b, "dirt") == 3).unwrap();
    assert_eq!(b.count("dirt"), 0, "刚丢出的东西有拾取冷却");
    b.beats_until("吸回背包", 200, |b| {
        (b.count("dirt"), ground(b, "dirt")) == (3, 0)
    })
    .unwrap();
}
