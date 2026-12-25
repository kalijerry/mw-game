//! 后期菜肴（`bio_cls_dish_later_1..3`）做菜、饱足/营养多样性结算、扩展炊具与图鉴存档验收测试。

use mw_mod_diet::{
    cookware, cookware_provides, garden_dish_ids, is_garden_dish, is_later_dish, later_dish_ids,
    verify_garden_ingredients, verify_later_menu, DietModule, DietSnapshot, DietSystem,
    KitchenSitesModule, KitchenSnapshot, DIET_ID, KITCHEN_SITES_ID, MIN_FEAST_DISHES,
};
use mw_runtime::{BlockPos, ModuleSet, RawCmd, System, World, WorldConfig};

fn world() -> World {
    ModuleSet::new()
        .add(DietModule)
        .add(KitchenSitesModule)
        .build(WorldConfig {
            seed: 7,
            tick_ms: 50,
            threads: 1,
        })
        .unwrap()
}

fn cmd(w: &mut World, op: u64, text: &str) -> Vec<u8> {
    let rev = w.snapshot::<DietSnapshot>().unwrap().0;
    w.submit(RawCmd {
        target: DIET_ID.into(),
        player: 1,
        op,
        expected_revision: rev,
        payload: text.as_bytes().to_vec(),
    })
    .unwrap()
    .output
}

fn kitchen_cmd(w: &mut World, op: u64, text: &str) {
    let rev = w.snapshot::<KitchenSnapshot>().unwrap().0;
    w.submit(RawCmd {
        target: KITCHEN_SITES_ID.into(),
        player: 1,
        op,
        expected_revision: rev,
        payload: text.as_bytes().to_vec(),
    })
    .unwrap();
}

fn snap(w: &World) -> &DietSnapshot {
    w.snapshot::<DietSnapshot>().unwrap().1
}

#[test]
fn later_menu_and_garden_ingredients_match_runtime_menu() {
    assert_eq!(later_dish_ids().len(), 85);
    assert_eq!(garden_dish_ids().len(), 70);
    assert!(verify_later_menu().is_ok(), "{:?}", verify_later_menu());
    assert!(
        verify_garden_ingredients().is_ok(),
        "{:?}",
        verify_garden_ingredients()
    );
    assert!(is_later_dish("base:dish_cake_berry"));
    assert!(is_later_dish("dish_steam_wheat_meat"));
    assert!(is_later_dish("base:dish_frozen_citrus"));
    assert!(!is_later_dish("base:dish_stew_berry_meat"));
    assert!(is_garden_dish("base:dish_stew_berry_meat"));
}

#[test]
fn extra_cookware_enables_steamed_and_frozen_dishes_on_stove() {
    assert_eq!(
        cookware_provides("base:cookware_steamer"),
        Some(&["蒸"][..])
    );
    assert_eq!(cookware_provides("cookware_icebox"), Some(&["冻"][..]));
    let wares: Vec<&str> = cookware().collect();
    assert!(wares.contains(&"cookware_steamer"));
    assert!(wares.contains(&"cookware_icebox"));

    let mut w = world();
    kitchen_cmd(&mut w, 1, "place 0 0 0");
    kitchen_cmd(&mut w, 2, "store 0 0 0 cookware_steamer 1");
    kitchen_cmd(&mut w, 3, "store 0 0 0 cookware_icebox 1");
    kitchen_cmd(&mut w, 4, "store 0 0 0 flour_wheat 2");
    kitchen_cmd(&mut w, 5, "store 0 0 0 cream 1");
    kitchen_cmd(&mut w, 6, "store 0 0 0 sugar 1");
    kitchen_cmd(&mut w, 7, "store 0 0 0 ice_shard 1");
    kitchen_cmd(&mut w, 8, "cook 0 0 0 dish_steam_wheat");
    kitchen_cmd(&mut w, 9, "cook 0 0 0 dish_frozen_plain");

    let view = &w.snapshot::<KitchenSnapshot>().unwrap().1[&BlockPos::new(0, 0, 0)];
    assert_eq!(view.out.get("dish_steam_wheat"), Some(&1));
    assert_eq!(view.out.get("dish_frozen_plain"), Some(&1));
}

#[test]
fn later_dishes_prepare_consume_nutrition_variety_and_persist() {
    let mut w = world();
    let mut op = 1u64;
    let mut run = |w: &mut World, text: &str| {
        let out = cmd(w, op, text);
        op += 1;
        out
    };

    run(&mut w, "player_join 1");
    run(&mut w, "kitchen_water 5000");
    for p in ["煮", "烤", "冻", "切", "蒸", "煎"] {
        run(&mut w, &format!("kitchen_process {p}"));
    }
    for (item, n) in [
        ("base:tea_dried", 1),
        ("base:flour_wheat", 4),
        ("base:sugar", 2),
        ("base:egg", 1),
        ("base:butter", 1),
        ("base:berry", 1),
        ("base:cream", 1),
        ("base:ice_shard", 1),
        ("base:citrus", 1),
        ("base:raw_meat", 1),
    ] {
        run(&mut w, &format!("bag_put 1 {item} {n}"));
    }

    // 4 道后期菜肴：茶（耗水 1000 微单位）、浆果蛋糕、柑橘冻、肉包（含蒸）。
    run(&mut w, "prepare 1 base:dish_infuse_tea");
    assert_eq!(snap(&w).kitchen_water_micro, 4000);
    run(&mut w, "prepare 1 base:dish_cake_berry");
    run(&mut w, "prepare 1 base:dish_frozen_citrus");
    run(&mut w, "prepare 1 base:dish_steam_wheat_meat");

    assert_eq!(snap(&w).total_cooked, 4);
    assert_eq!(snap(&w).recipe_book.cooked_distinct, MIN_FEAST_DISHES);
    assert_eq!(snap(&w).recipe_book.cooked_later_distinct, 4);
    assert!(snap(&w).milestone().feast_ready);

    // 进食前消耗饱食度以确认饱足回填与营养/多样性结算。
    let mut sys = DietSystem::empty();
    sys.command(0, b"player_join 1").unwrap();
    sys.command(0, b"kitchen_water 3000").unwrap();
    for p in ["煮", "烤", "冻", "切", "蒸"] {
        sys.command(0, format!("kitchen_process {p}").as_bytes())
            .unwrap();
    }
    for (item, n) in [
        ("base:tea_dried", 1),
        ("base:flour_wheat", 4),
        ("base:sugar", 2),
        ("base:egg", 1),
        ("base:butter", 1),
        ("base:berry", 1),
        ("base:cream", 1),
        ("base:ice_shard", 1),
        ("base:citrus", 1),
        ("base:raw_meat", 1),
    ] {
        sys.command(0, format!("bag_put 1 {item} {n}").as_bytes())
            .unwrap();
    }
    sys.command(0, b"prepare 1 base:dish_infuse_tea").unwrap();
    sys.command(0, b"prepare 1 base:dish_cake_berry").unwrap();
    sys.command(0, b"prepare 1 base:dish_frozen_citrus")
        .unwrap();
    sys.command(0, b"prepare 1 base:dish_steam_wheat_meat")
        .unwrap();

    // 直接用 PlayerDiet 校验 4 道后期菜肴进食后的饱足、营养与多样性结算。
    let mut diet = mw_mod_diet::PlayerDiet::fresh();
    diet.exert_micro(12 * 4 * 1_000_000); // 消耗至低饱食以留出进食空间
    let bar_before = diet.bar();
    let menu = mw_diet::menu::menu();
    for id in [
        "base:dish_infuse_tea",
        "base:dish_cake_berry",
        "base:dish_frozen_citrus",
        "base:dish_steam_wheat_meat",
    ] {
        let (dish, _) = &menu[id];
        diet.exert_micro(12 * 4_000_000);
        assert!(diet.eat(id, dish.base_satiety, &dish.categories), "{id}");
    }
    let rules = mw_mod_diet::DietRules {
        nutrients: true,
        variety: true,
    };
    let nut = diet.nutrition(&rules);
    assert!(nut.bar > bar_before);
    assert_eq!(nut.variety, 4);
    assert!(nut.nutrients.iter().any(|&v| v > 0));

    // 验证保存重读保留图鉴进度与水肥扣减。
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    let rs = restored.snapshot();
    assert_eq!(rs.recipe_book.cooked_distinct, 4);
    assert_eq!(rs.recipe_book.cooked_later_distinct, 4);
    assert!(rs.milestone().feast_ready);
    assert_eq!(rs.kitchen_water_micro, 2000);
    assert_eq!(rs.total_cooked, 4);
}
