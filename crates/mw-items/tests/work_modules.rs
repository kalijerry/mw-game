//! 拿改装件点身上的工装：装进去、两个封顶、效果并进饰品栏。

use mw_items::{Catalog, ItemStack, PlayerInv};

#[test]
fn modules_go_into_worn_work_clothes() {
    let mut catalog = Catalog::default();
    let items = r#"{"items": [
        {"key": "work_jacket_t1", "name": "外套", "category": "material", "max_stack": 1, "color": 0,
         "armor": {"slot": "chest", "defense": 2, "toughness": 0,
                   "knockback_resistance_permille": 0, "max_durability": 80}},
        {"key": "armor_mod_breath", "name": "呼吸", "category": "material", "max_stack": 64, "color": 0},
        {"key": "armor_mod_featherfall", "name": "缓降", "category": "material", "max_stack": 64, "color": 0}
    ]}"#;
    catalog.append(items, r#"{"recipes": []}"#).unwrap();
    let (reg, _) = catalog.build().unwrap();
    let item = |key: &str| reg.id(key).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&reg);
    inv.armor
        .set(1, Some(ItemStack::new(item("work_jacket_t1"), 1)));
    for name in ["armor_mod_breath", "armor_mod_featherfall"] {
        inv.cursor.0 = Some(ItemStack::new(item(name), 2));
        inv.click_armor(&reg, 1);
        assert_eq!(inv.cursor.0.map(|c| c.count), Some(1), "{name}");
        // 同一种装不第二次。
        inv.click_armor(&reg, 1);
        assert_eq!(inv.cursor.0.map(|c| c.count), Some(1), "{name}");
    }
    let loadout = inv.loadout(&reg);
    assert_eq!(loadout.breath_ms(1000), 3000);
    assert_eq!(loadout.fall_damage(10), 5);
    assert_eq!(reg.work_modules(inv.armor.get(1).unwrap()).len(), 2);
}
