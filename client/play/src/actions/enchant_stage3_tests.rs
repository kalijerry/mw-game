//! 单机铭刻附魔回归测试：`Dropped` 无损携带 `ench.v1` 附加数据。

use crate::chests::{Chest, Chests};
use mw_items::enchant::{EnchantData, EnchantEntry};
use mw_items::ItemStack;
use mw_mod_drops::DropsRead;
use mw_world::{BlockPos, BlockRegistry, World};

fn ench(entries: &[(&str, u8)]) -> EnchantData {
    let mut d = EnchantData {
        version: 1,
        imprints_used: 0,
        entries: entries
            .iter()
            .map(|(id, lv)| EnchantEntry::new(*id, *lv))
            .collect(),
        trailing: Vec::new(),
    };
    d.sort_entries();
    d
}

#[test]
fn dropped_preserves_ench_v1_from_broken_chest_into_loose_drops() {
    let game = super::tests::catalog_game();
    let (items, _) = game.shared_catalog();
    let chest_id = game.registry().lookup("base:chest").unwrap();
    let pos = BlockPos::new(2, 65, 2);

    let pick_id = items.id("iron_pick").unwrap();
    let expected = ench(&[("quick_hand", 2), ("auto_smelt", 1)]);
    let enchanted = items
        .with_enchant(ItemStack::new(pick_id, 1), Some(&expected))
        .unwrap();
    let data_handle = enchanted
        .data
        .expect("enchanted pick must carry ItemData")
        .0
        + 1;

    let mut chests = Chests::new(game.registry(), items.clone());
    let mut chest = Chest::new(27, items.clone());
    chest.give(enchanted);
    chests.restore(pos, chest);

    let event = mw_world::WorldEvent::BlockChanged {
        pos,
        old: chest_id,
        new: mw_world::AIR,
    };
    // 不装区块，绕过带数据箱子的常规防误删守卫，直接验证 `on_events -> Dropped` 无损链路。
    let dropped = chests.on_events(&World::new(), &[event]);
    assert_eq!(dropped.len(), 1);
    assert_eq!(dropped[0].data_items, vec![(pick_id.0, 1, data_handle)]);

    let mut drops = mw_mod_drops::DropsSystem::default().with_items(items.clone());
    let spilled = crate::dropped::emit_dropped(&mut drops, &items, dropped);
    assert!(spilled.is_empty());
    let spawned: Vec<_> = drops.iter().copied().collect();
    assert_eq!(spawned.len(), 1);
    assert_eq!(spawned[0].item, pick_id.0);
    let bytes = drops.legacy_bytes();
    let mut restored = mw_mod_drops::DropsSystem::default().with_items(items.clone());
    restored.load_legacy(&bytes).unwrap();
    let key = restored.get(spawned[0].id).expect("drop must exist").key;
    let raw_ench = key
        .data
        .iter()
        .find(|(k, _)| k == mw_items::ENCH_DATA_KEY)
        .map(|(_, v)| v.as_slice())
        .expect("ench.v1 must survive Dropped -> Loose roundtrip");
    assert_eq!(mw_items::enchant::decode_ench(raw_ench).unwrap(), expected);
}
