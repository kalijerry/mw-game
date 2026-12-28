//! 底座燃料熔炉的规则：燃料表、熔炼、缺料暂停。推进规则在 `mw-mod-containers`，
//! 默认配方在 `mw-sandbox`，两者在这里一起核对。

use mw_items::{ItemRegistry, ItemStack, RecipeRegistry};
use mw_mod_containers::{fuel_burn_ms, step_furnace, Burn, FURNACE_FUEL_SLOT, FURNACE_SLOTS};

const FUEL: usize = FURNACE_FUEL_SLOT as usize;
const OUTPUT: usize = 3;

type Slots = [Option<ItemStack>; FURNACE_SLOTS];

/// 按 500 毫秒一步走过 `ms` 毫秒。
fn step_ms(
    slots: &mut Slots,
    burn: &mut Burn,
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    mut ms: u64,
) {
    while ms > 0 {
        let step = ms.min(500);
        step_furnace(slots, burn, items, recipes, step);
        ms -= step;
    }
}

fn stack(items: &ItemRegistry, key: &str, count: u32) -> Option<ItemStack> {
    Some(ItemStack::new(items.id(key).unwrap(), count))
}

#[test]
fn fuel_burn_table_matches_defaults() {
    assert_eq!(fuel_burn_ms("coal"), Some(32_000));
    assert_eq!(fuel_burn_ms("charcoal"), Some(24_000));
    for log in ["log", "log_birch", "log_pine", "log_steam"] {
        assert_eq!(fuel_burn_ms(log), Some(12_000), "{log}");
    }
    assert_eq!(fuel_burn_ms("plank"), Some(6_000));
    assert_eq!(fuel_burn_ms("stick"), Some(2_000));
    assert_eq!(fuel_burn_ms("stone"), None);
}

#[test]
fn smelts_copper_iron_glass_stone_and_charcoal() {
    let cases = [
        ("copper_ore", "copper_ingot", 3_000),
        ("iron_ore", "iron_ingot", 4_000),
        ("sand", "glass", 3_000),
        ("cobble", "stone", 3_000),
        ("log", "charcoal", 4_000),
    ];
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    for (in_key, out_key, time_ms) in cases {
        let mut slots: Slots = [None; FURNACE_SLOTS];
        let mut burn = Burn::default();
        slots[0] = stack(&items, in_key, 1);
        slots[FUEL] = stack(&items, "coal", 1);
        step_ms(&mut slots, &mut burn, &items, &recipes, time_ms);
        assert_eq!(
            slots[OUTPUT],
            stack(&items, out_key, 1),
            "{in_key} -> {out_key}"
        );
        assert!(slots[0].is_none());
    }
}

/// 默认配方里没有双输入的熔炉配方，这里用一条自备的核对规则。
#[test]
fn supports_two_input_furnace_recipe() {
    let items = ItemRegistry::from_json(
        r#"{"items": [
            {"key": "sand", "name": "沙子", "category": "material", "max_stack": 64, "color": 1},
            {"key": "coal", "name": "煤", "category": "material", "max_stack": 64, "color": 2},
            {"key": "glass", "name": "玻璃", "category": "material", "max_stack": 64, "color": 3}
        ]}"#,
    )
    .unwrap();
    let recipes = RecipeRegistry::from_json(
        &items,
        r#"{"recipes": [{"id": "two_inputs", "station": "furnace",
            "inputs": [{"item": "sand", "count": 2}, {"item": "coal", "count": 1}],
            "time_ms": 6000, "energy": 0, "output": {"item": "glass", "count": 1}}]}"#,
    )
    .unwrap();
    let mut slots: Slots = [None; FURNACE_SLOTS];
    let mut burn = Burn::default();
    slots[0] = stack(&items, "sand", 2);
    slots[1] = stack(&items, "coal", 1);
    slots[FUEL] = stack(&items, "coal", 1);
    step_ms(&mut slots, &mut burn, &items, &recipes, 6_000);
    assert_eq!(slots[OUTPUT], stack(&items, "glass", 1));
    assert!(slots[..2].iter().all(Option::is_none));
}

#[test]
fn pauses_on_fuel_exhaustion_and_resumes_when_refueled() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let mut slots: Slots = [None; FURNACE_SLOTS];
    let mut burn = Burn::default();
    slots[0] = stack(&items, "iron_ore", 1);
    slots[FUEL] = stack(&items, "stick", 1);
    step_ms(&mut slots, &mut burn, &items, &recipes, 2_500);
    assert_eq!((burn.fuel_left_ms, burn.progress_ms), (0, 2_000));
    assert_eq!(burn.duration_ms, 4_000);
    assert_eq!(burn.recipe.as_deref(), Some("smelt_iron"));
    assert!(slots[OUTPUT].is_none());

    slots[FUEL] = stack(&items, "stick", 1);
    step_ms(&mut slots, &mut burn, &items, &recipes, 2_000);
    assert_eq!(slots[OUTPUT], stack(&items, "iron_ingot", 1));
}

/// 没有配方拿煤当料时煤只能当燃料；有这样的配方（轻量版的硅片）时原料槽照收。
#[test]
fn coal_is_fuel_only_unless_a_furnace_recipe_uses_it() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let fuel_only = mw_mod_containers::fuel_only_items(&items, &recipes);
    for key in ["coal", "charcoal", "plank", "stick"] {
        assert!(fuel_only.contains(key), "{key}");
    }
    // 原木还能烧成木炭。
    assert!(!fuel_only.contains("log"));

    let uses_coal = RecipeRegistry::from_json(
        &items,
        r#"{"recipes": [{"id": "coal_input", "station": "furnace",
            "inputs": [{"item": "sand", "count": 2}, {"item": "coal", "count": 1}],
            "time_ms": 6000, "energy": 0, "output": {"item": "glass", "count": 1}}]}"#,
    )
    .unwrap();
    assert!(!mw_mod_containers::fuel_only_items(&items, &uses_coal).contains("coal"));
}
