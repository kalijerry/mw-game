//! 模块护甲从工作台到穿在身上：部件做得出、不和别的配方撞，装上后有防护和效果。

use mw_items::{Grid, ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};

fn book() -> (ItemRegistry, RecipeRegistry) {
    mw_content::default_items().unwrap()
}

fn stack(reg: &ItemRegistry, key: &str, count: u32) -> ItemStack {
    ItemStack::new(reg.id(key).unwrap_or_else(|| panic!("缺少 {key}")), count)
}

#[test]
fn every_part_recipe_is_the_one_its_layout_makes() {
    let (_, recipes) = book();
    let mine: Vec<_> = recipes
        .all()
        .iter()
        .filter(|r| r.id.starts_with("shardm_armor_"))
        .collect();
    // 16 种甲片、3 种衬里、4 种扣件、4 个护甲胚、钢丝网、助跳改装件。
    assert_eq!(mine.len(), 29);
    for r in mine {
        let mut grid = Grid::new(3, 3);
        let mw_items::recipe::Kind::Shaped { w, cells, .. } = &r.kind else {
            panic!("{} 应是有序配方", r.id);
        };
        for (i, cell) in cells.iter().enumerate() {
            if let Some(item) = cell {
                grid.cells
                    .set(i / w * 3 + i % w, Some(ItemStack::new(*item, 1)));
            }
        }
        assert_eq!(grid.find(&recipes).map(|f| &f.id), Some(&r.id));
    }
}

fn wear(reg: &ItemRegistry, p: &mut PlayerInv, slot: usize, frame: &str) {
    p.cursor.0 = Some(stack(reg, frame, 1));
    p.click_armor(reg, slot);
    assert_eq!(p.cursor.0, None);
}

/// 拿 `count` 件部件点护甲格，返回手上剩几件。
fn click(reg: &ItemRegistry, p: &mut PlayerInv, slot: usize, part: &str, count: u32) -> u32 {
    p.cursor.0 = Some(stack(reg, part, count));
    p.click_armor(reg, slot);
    let left = p.cursor.0.map_or(0, |s| s.count);
    p.cursor.0 = None;
    left
}

fn suit(reg: &ItemRegistry, material: &str) -> PlayerInv {
    let mut p = PlayerInv::default();
    for (slot, part) in ["head", "chest", "legs", "feet"].iter().enumerate() {
        wear(reg, &mut p, slot, &format!("armor_{part}"));
        click(reg, &mut p, slot, &format!("plate_{part}_{material}"), 4);
        click(reg, &mut p, slot, "lining_cloth", 1);
        click(reg, &mut p, slot, "fastener_plain", 1);
    }
    p
}

#[test]
fn a_frame_protects_only_once_all_three_parts_are_in() {
    let (reg, _) = book();
    let mut p = PlayerInv::default();
    wear(&reg, &mut p, 1, "armor_chest");
    assert_eq!(p.armor_stats(&reg).defense, 0);
    // 甲片不够一件的用量、部位不对，都装不上。
    assert_eq!(click(&reg, &mut p, 1, "plate_chest_steel", 3), 3);
    assert_eq!(click(&reg, &mut p, 1, "plate_head_steel", 4), 4);
    assert_eq!(click(&reg, &mut p, 1, "plate_chest_steel", 5), 1);
    assert_eq!(click(&reg, &mut p, 1, "lining_wire_mesh", 1), 0);
    assert_eq!(p.armor_stats(&reg).defense, 0);
    let frame = p.armor.get(1).unwrap();
    assert_eq!(reg.armor_durability(frame), None);
    // 没装齐时挨打不会把护甲胚打坏。
    assert_eq!(p.damage_worn_armor(&reg, 40), 0);
    assert_eq!(click(&reg, &mut p, 1, "fastener_steel", 1), 0);
    let stats = p.armor_stats(&reg);
    assert_eq!((stats.defense, stats.toughness), (8, 3));
    assert_eq!(
        reg.armor_durability(p.armor.get(1).unwrap()),
        Some((300, 300))
    );
}

#[test]
fn materials_trade_protection_against_speed() {
    let (reg, _) = book();
    let leather = suit(&reg, "leather");
    let steel = suit(&reg, "steel");
    assert!(steel.armor_stats(&reg).defense > leather.armor_stats(&reg).defense);
    assert_eq!(leather.loadout(&reg).speed(1000), 1120);
    assert_eq!(steel.loadout(&reg).speed(1000), 1000);
}

#[test]
fn a_matching_suit_wears_slower_and_plates_mend_it() {
    let (reg, _) = book();
    let mut p = suit(&reg, "bronze");
    assert_eq!(p.armor_hit_wear(&reg, 40), 8);
    p.damage_worn_armor(&reg, 400);
    let left = |p: &PlayerInv| reg.armor_durability(p.armor.get(1).unwrap()).unwrap().0;
    assert_eq!(left(&p), 70);
    // 别的材料补不了。
    assert_eq!(click(&reg, &mut p, 1, "plate_chest_steel", 1), 1);
    assert_eq!(click(&reg, &mut p, 1, "plate_chest_bronze", 2), 1);
    assert_eq!(left(&p), 108);
}

#[test]
fn mods_change_falling_breathing_and_stepping() {
    let (reg, _) = book();
    let mut p = suit(&reg, "titanium");
    assert!(!p.armor_steps_up(&reg));
    // 助跳只能装在脚上，水下呼吸只能装在头上。
    assert_eq!(click(&reg, &mut p, 1, "armor_mod_step", 1), 1);
    assert_eq!(click(&reg, &mut p, 3, "armor_mod_step", 1), 0);
    assert_eq!(click(&reg, &mut p, 3, "armor_mod_featherfall", 1), 0);
    assert_eq!(click(&reg, &mut p, 0, "armor_mod_breath", 1), 0);
    assert!(p.armor_steps_up(&reg));
    let worn = p.loadout(&reg);
    assert_eq!(worn.fall_damage(10), 5);
    assert_eq!(worn.breath_ms(10_000), 30_000);
}
