//! 露营套装、篝火直烤/信号炊烟、炉具燃熄状态、干草捆减伤与蛋糕进食/比较器定向测试。

use mw_sandbox::bed::{is_straw_bed, is_villager_claimable_bed, register_bed_block, STRAW_BED};
use mw_sandbox::blocks::register_basic_blocks;
use mw_sandbox::campfire::{
    is_any_campfire, is_campfire, register_campfire_blocks, CAMPFIRE_UNLIT,
};
use mw_sandbox::campfire_cook::{
    cook_output, smoke_height, toggle_action, CampfireCook, CampfireToggle, CAMPFIRE_COOK_MS,
    SMOKE_HEIGHT_NORMAL, SMOKE_HEIGHT_SIGNAL,
};
use mw_sandbox::camping::{
    cake_bites_left, cake_comparator_level, cake_next_block, cushion_name, cushion_seat_pos,
    hay_bale_fall_damage, is_cushion, register_camping_tail, wool_slab_name, CAKE, CAKE_BLOCKS,
    COLORS_16, HAY_BALE,
};
use mw_sandbox::mapping::{drop_for_block, is_no_drop};
use mw_sandbox::utility_blocks::{
    register_utility_blocks, BLAST_FURNACE_LIT, FURNACE_LIT, SMOKER_LIT,
};
use mw_world::{BlockRegistry, Registry};

#[test]
fn camping_tail_registers_lit_furnaces_unlit_campfire_straw_bed_cushions_and_cake() {
    let mut reg = Registry::new();
    register_basic_blocks(&mut reg).unwrap();
    register_bed_block(&mut reg).unwrap();
    register_campfire_blocks(&mut reg).unwrap();
    register_utility_blocks(&mut reg).unwrap();
    let before = reg.len();
    register_camping_tail(&mut reg).unwrap();
    assert!(reg.len() > before);

    for name in [FURNACE_LIT, BLAST_FURNACE_LIT, SMOKER_LIT] {
        let id = reg.lookup(name).unwrap();
        assert!(reg.emission(id) > 0, "{name}");
    }
    for name in ["base:furnace", "base:blast_furnace", "base:smoker"] {
        let id = reg.lookup(name).unwrap();
        assert_eq!(reg.emission(id), 0, "{name}");
    }

    let unlit = reg.lookup(CAMPFIRE_UNLIT).unwrap();
    assert_eq!(reg.emission(unlit), 0);
    assert!(!is_campfire(CAMPFIRE_UNLIT));
    assert!(is_any_campfire(CAMPFIRE_UNLIT));

    assert!(reg.lookup(STRAW_BED).is_some());
    assert!(is_straw_bed(STRAW_BED));
    assert!(!is_villager_claimable_bed(STRAW_BED));
    assert!(is_villager_claimable_bed("base:bed"));

    assert!(reg.lookup(HAY_BALE).is_some());
    assert_eq!(hay_bale_fall_damage(0), 0);
    assert_eq!(hay_bale_fall_damage(1), 0);
    assert_eq!(hay_bale_fall_damage(5), 1);
    assert_eq!(hay_bale_fall_damage(10), 2);
    assert_eq!(hay_bale_fall_damage(20), 4);

    for color in COLORS_16 {
        let slab = wool_slab_name(color);
        let cushion = cushion_name(color);
        assert!(reg.lookup(&slab).is_some(), "{slab}");
        let cid = reg.lookup(&cushion).unwrap();
        let def = reg.def(cid).unwrap();
        assert!(is_cushion(&cushion));
        assert!(!def.solid && def.usable && def.needs_support);
    }
    assert_eq!(cushion_seat_pos([4, 64, -2]), [4.5, 64.2, -1.5]);

    let (items, recipes) = mw_sandbox::builtin().unwrap();
    assert_eq!(
        drop_for_block(&items, CAMPFIRE_UNLIT).as_deref(),
        Some("campfire")
    );
    assert_eq!(
        drop_for_block(&items, FURNACE_LIT).as_deref(),
        Some("furnace")
    );
    assert_eq!(
        drop_for_block(&items, BLAST_FURNACE_LIT).as_deref(),
        Some("blast_furnace")
    );
    assert_eq!(
        drop_for_block(&items, SMOKER_LIT).as_deref(),
        Some("smoker")
    );
    let straw_id = items.id("straw_bed").unwrap();
    assert_eq!(recipes.makers(straw_id)[0].output.count, 4);
    for color in COLORS_16 {
        let cid = items.id(&format!("cushion_{color}")).unwrap();
        assert_eq!(recipes.makers(cid).len(), 1);
    }
    for (idx, &cake) in CAKE_BLOCKS.iter().enumerate() {
        assert!(reg.lookup(cake).is_some());
        assert!(is_no_drop(cake));
        assert_eq!(cake_bites_left(cake), Some(7 - idx as u8));
        assert_eq!(cake_comparator_level(cake), Some((7 - idx as u8) * 2));
        let next = if idx + 1 < CAKE_BLOCKS.len() {
            CAKE_BLOCKS[idx + 1]
        } else {
            "base:air"
        };
        assert_eq!(cake_next_block(cake), Some(next));
    }
    assert_eq!(cake_comparator_level(CAKE), Some(14));
    assert_eq!(cake_comparator_level("base:air"), Some(0));
}

#[test]
fn campfire_cook_slots_toggle_smoke_and_codec() {
    let mut cook = CampfireCook::default();
    assert!(cook.push("raw_fish"));
    assert!(cook.push("raw_meat"));
    assert!(cook.push("raw_beef"));
    assert!(cook.push("raw_fish"));
    assert!(!cook.push("raw_fish"), "最多 4 份");
    assert_eq!(cook.len(), 4);
    assert!(!cook.push("iron_ore"));
    assert_eq!(cook_output("raw_fish"), Some("cooked_fish"));
    assert_eq!(cook_output("iron_ore"), None);

    let mut bytes = Vec::new();
    cook.encode_into(&mut bytes);
    let mut reader = bytes.as_slice();
    assert_eq!(CampfireCook::decode_from(&mut reader).unwrap(), cook);
    assert!(reader.is_empty());

    assert!(cook.advance(CAMPFIRE_COOK_MS - 1).is_empty());
    let popped = cook.advance(1);
    assert_eq!(
        popped,
        ["cooked_fish", "roast_meat", "roast_meat", "cooked_fish"]
    );
    assert!(cook.is_empty());

    assert_eq!(
        toggle_action(true, "bucket_water"),
        Some(CampfireToggle::Extinguish { wear_tool: false })
    );
    assert_eq!(
        toggle_action(true, "iron_shovel"),
        Some(CampfireToggle::Extinguish { wear_tool: true })
    );
    assert_eq!(toggle_action(false, "bucket_water"), None);
    assert_eq!(
        toggle_action(false, "fire_starter"),
        Some(CampfireToggle::Relight)
    );
    assert_eq!(smoke_height("base:dirt"), SMOKE_HEIGHT_NORMAL);
    assert_eq!(smoke_height(HAY_BALE), SMOKE_HEIGHT_SIGNAL);
}
