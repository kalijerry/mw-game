//! 远行背囊按版本装配，背上能用最后一格，卸下妥善安置内容物。
#![cfg(feature = "factory")]

use mw_items::{ItemStack, PlayerInv};
use mw_play::Edition;

#[test]
fn expedition_pack_adds_twenty_four_slots_and_cannot_nest() {
    for edition in [Edition::Full, Edition::Light] {
        let (items, recipes) = mw_play::edition_items(edition).unwrap();
        let pack = items.id("pack_expedition").unwrap();
        let dirt = items.id("dirt").unwrap();
        assert_eq!(items.get(pack).max_stack, 1);
        assert!(recipes
            .makers(pack)
            .iter()
            .any(|r| r.station == "workbench"));
        let mut player = PlayerInv::new();
        player.inv.set(0, Some(ItemStack::new(pack, 1)));
        assert!(player.equip(&items, 0));
        assert!(player.fit(&items).is_empty());
        assert_eq!(player.pack.len(), 24);
        assert!(!player.pack_allows(&items, pack));
        assert!(!player.pack_allows(&items, items.id("frame_pack").unwrap()));
        assert!(player.pack_allows(&items, dirt));
        player.pack.set(23, Some(ItemStack::new(dirt, 7)));
        player.inv.set(0, player.back.get(0));
        player.back.set(0, None);
        assert!(player.fit(&items).is_empty());
        assert_eq!(player.pack.len(), 0);
        assert_eq!(player.inv.count(dirt), 7);
        assert_eq!(player.inv.count(pack), 1);
    }
}
