//! 气动滑翔翼主题数据、破损保护、材料修复、坚韧词条与烟花载荷测试。

use mw_items::enchant::{EnchantData, EnchantEntry, ENCH_VERSION};
use mw_items::{Grid, ItemStack};
use mw_sandbox::builtin;
use mw_sandbox::glide::{
    decode_firework, encode_firework, firework_flight_tier, is_aero_glider_broken,
    is_usable_aero_glider, mend_aero_glider, payload_of_stack, repair_aero_glider,
    wear_aero_glider, with_firework_payload, FireworkColor, FireworkPayload, FireworkShape,
    AERO_GLIDER_KEY, AERO_GLIDER_MIN_DURABILITY, FIREWORK_ROCKET_KEYS,
};

#[test]
fn aero_glider_wear_stops_at_broken_protection_and_repairs() {
    let (items, _) = builtin().unwrap();
    let id = items.id(AERO_GLIDER_KEY).unwrap();
    let fresh = ItemStack::new(id, 1);
    assert!(is_usable_aero_glider(&items, fresh));
    assert!(!is_aero_glider_broken(&items, fresh));

    let worn = wear_aero_glider(&items, fresh, 9999, 42);
    assert_eq!(
        items.armor_durability(worn),
        Some((AERO_GLIDER_MIN_DURABILITY, 432))
    );
    assert!(is_aero_glider_broken(&items, worn));
    assert!(!is_usable_aero_glider(&items, worn));

    let repaired = repair_aero_glider(&items, worn, 1).expect("材料修复应恢复耐久");
    assert!(is_usable_aero_glider(&items, repaired));
    assert!(items.armor_durability(repaired).unwrap().0 > 100);

    let mended = mend_aero_glider(&items, worn, 50).expect("修补应恢复耐久");
    assert!(is_usable_aero_glider(&items, mended));
    assert_eq!(items.armor_durability(mended), Some((51, 432)));
}

#[test]
fn unbreaking_reduces_aero_glider_wear_deterministically() {
    let (items, _) = builtin().unwrap();
    let id = items.id(AERO_GLIDER_KEY).unwrap();
    let ench = EnchantData {
        version: ENCH_VERSION,
        entries: vec![EnchantEntry::new("unbreaking", 3)],
        ..Default::default()
    };
    let mut stack = items
        .with_enchant(ItemStack::new(id, 1), Some(&ench))
        .unwrap();
    let mut skipped = 0usize;
    for step in 0..40u64 {
        let before = items.armor_wear(stack);
        stack = wear_aero_glider(&items, stack, 1, 777 + step);
        if items.armor_wear(stack) == before {
            skipped += 1;
        }
    }
    assert!(skipped > 0, "坚韧加固 III 应在确定性判定中跳过部分损耗");
}

#[test]
fn firework_payload_supports_all_16_colors_and_4_shapes() {
    for color in FireworkColor::ALL {
        for shape in FireworkShape::ALL {
            for flight in 1..=3 {
                let p = FireworkPayload {
                    flight,
                    color,
                    shape,
                    trail: true,
                    twinkle: flight == 3,
                };
                assert_eq!(decode_firework(&encode_firework(p)), Some(p));
            }
        }
    }
    assert_eq!(decode_firework(&[1, 0, 0, 0]), None);
    assert_eq!(decode_firework(&[1, 1, 16, 0]), None);
    assert_eq!(decode_firework(&[1, 1, 0, 0x10]), None);
    assert_eq!(decode_firework(&[2, 1, 0, 0]), None);

    let (items, _) = builtin().unwrap();
    for (idx, key) in FIREWORK_ROCKET_KEYS.iter().enumerate() {
        let tier = (idx + 1) as u8;
        assert_eq!(firework_flight_tier(key), Some(tier));
        let stack = ItemStack::new(items.id(key).unwrap(), 1);
        let custom = FireworkPayload {
            flight: tier,
            color: FireworkColor::Violet,
            shape: FireworkShape::Cluster,
            trail: true,
            twinkle: true,
        };
        let encoded = with_firework_payload(&items, stack, custom);
        assert_eq!(payload_of_stack(&items, encoded), Some(custom));
    }
    let low_key = items.id(FIREWORK_ROCKET_KEYS[0]).unwrap();
    let spoofed = with_firework_payload(
        &items,
        ItemStack::new(low_key, 1),
        FireworkPayload {
            flight: 3,
            color: FireworkColor::Sky,
            shape: FireworkShape::Star,
            trail: true,
            twinkle: false,
        },
    );
    assert_eq!(payload_of_stack(&items, spoofed).unwrap().flight, 1);
}

#[test]
fn glide_recipes_work_in_pure_sandbox() {
    let (items, recipes) = builtin().unwrap();
    let mut g = Grid::new(3, 3);
    g.cells.set(
        0,
        Some(ItemStack::new(items.id("blank_scroll").unwrap(), 1)),
    );
    g.cells
        .set(1, Some(ItemStack::new(items.id("gunpowder").unwrap(), 1)));
    g.cells
        .set(2, Some(ItemStack::new(items.id("gunpowder").unwrap(), 1)));
    g.cells
        .set(3, Some(ItemStack::new(items.id("gunpowder").unwrap(), 1)));
    let out = g.craft_once(&items, &recipes).expect("三档火箭配方应可用");
    assert_eq!(items.get(out.item).key, "firework_rocket_3");
    assert_eq!(out.count, 3);
}
