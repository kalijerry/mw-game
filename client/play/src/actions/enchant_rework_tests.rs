//! `Furnace::drop_data_items` 保留 `ench.v1`，创造丢弃清空 `data_items`。

use mw_items::enchant::{EnchantData, EnchantEntry};
use mw_items::ItemStack;
use mw_world::BlockPos;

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
fn furnace_drop_data_items_and_creative_discard_clear_data_items() {
    let items = crate::default_items().unwrap().0;
    let pick_id = items.id("iron_pick").unwrap();
    let expected = ench(&[("quick_hand", 3)]);
    let enchanted = items
        .with_enchant(ItemStack::new(pick_id, 1), Some(&expected))
        .unwrap();
    let handle = enchanted.data.unwrap().0 + 1;
    let mut furnace = crate::furnaces::Furnace::new();
    furnace.inputs[0] = Some(enchanted);
    assert!(furnace.drop_items().is_empty());
    assert_eq!(furnace.drop_data_items(), vec![(pick_id.0, 1, handle)]);

    let kept = crate::creative::discard_items(vec![crate::dropped::Dropped {
        pos: BlockPos::new(0, 64, 0),
        items: vec![(1, 2)],
        data_items: vec![(pick_id.0, 1, handle)],
        fluids: vec![(3, 500)],
    }]);
    assert_eq!(kept.len(), 1);
    assert!(kept[0].items.is_empty());
    assert!(kept[0].data_items.is_empty());
    assert_eq!(kept[0].fluids, vec![(3, 500)]);
}
