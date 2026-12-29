//! 纯底座炼药台、炼药锅、药水配方、牛奶桶与比较器回归测试。

use mw_items::{Grid, ItemStack};
use mw_sandbox::brewing::{
    register_brewing_blocks, BrewingStand, BREWING_STAND, BREW_DURATION_MS, CAULDRON,
};
use mw_sandbox::brewing_recipes::{
    brew_step, effect_code, is_milk_bucket, BrewBottle, PotionForm, DEFAULT_DURATION_MS,
    EXTENDED_DURATION_MS, FROST_DURATION_MS, LINGERING_TIME_DIV, STRONG_DURATION_MS,
};
use mw_sandbox::cauldron::{Cauldron, CauldronContents, DripSource, DRIP_LAVA_MS, DRIP_WATER_MS};
use mw_world::{BlockRegistry, Registry};

#[test]
fn brewing_stand_full_pipeline_and_frost_arrow_craft() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    for key in [
        "brewing_stand",
        "cauldron",
        "glass_bottle",
        "water_bottle",
        "milk_bucket",
        "powder_snow_bucket",
        "blaze_powder",
        "ice_ball",
        "frost_potion",
        "frost_arrow",
        "potion",
        "splash_potion",
        "lingering_potion",
        "tipped_arrow",
    ] {
        assert!(items.id(key).is_some(), "missing pure-base item {key}");
    }
    assert!(is_milk_bucket("milk_bucket"));
    assert!(is_milk_bucket("base:milk_bucket"));
    assert!(!is_milk_bucket("bucket_water"));

    // 工作台可合成霜冻药箭（8 箭围 1 霜冻药水）。
    let mut grid = Grid::new(3, 3);
    let arrow = items.id("arrow_flint").unwrap();
    let frost = items.id("frost_potion").unwrap();
    for s in 0..9 {
        let id = if s == 4 { frost } else { arrow };
        grid.cells.set(s, Some(ItemStack::new(id, 1)));
    }
    let crafted = grid.craft_once(&items, &recipes).unwrap();
    assert_eq!(crafted.item, items.id("frost_arrow").unwrap());
    assert_eq!(crafted.count, 8);

    // 方块注册。
    let mut reg = Registry::new();
    let ids = register_brewing_blocks(&mut reg).unwrap();
    assert_eq!(ids.len(), 2);
    assert!(reg.lookup(BREWING_STAND).is_some());
    assert!(reg.lookup(CAULDRON).is_some());
    assert!(register_brewing_blocks(&mut reg).unwrap().is_empty());

    // 炼药台：水瓶 -> 奇异底液 -> 迅捷 -> 延长 / 强化 / 发酵反转 / 喷溅 / 滞留。
    let mut stand = BrewingStand::new();
    assert_eq!(stand.comparator_signal(), 0);
    stand.bottles = [Some(BrewBottle::Water), Some(BrewBottle::Water), None];
    stand.add_fuel(1);
    stand.ingredient = Some(("ember_wart".into(), 1));
    assert!(stand.comparator_signal() > 0 && stand.comparator_signal() <= 15);
    assert_eq!(stand.tick(BREW_DURATION_MS / 2), 0);
    assert_eq!(stand.progress_ms, BREW_DURATION_MS / 2);
    assert_eq!(stand.tick(BREW_DURATION_MS / 2), 1);
    assert_eq!(stand.bottles[0], Some(BrewBottle::Awkward));
    assert_eq!(stand.bottles[1], Some(BrewBottle::Awkward));

    // 冰球酿造霜冻药水。
    let mut frost_stand = stand.clone();
    frost_stand.ingredient = Some(("ice_ball".into(), 1));
    assert_eq!(frost_stand.tick(BREW_DURATION_MS), 1);
    assert_eq!(
        frost_stand.bottles[0],
        Some(BrewBottle::Potion {
            effect: effect_code::FROSTBITE,
            amplifier: 0,
            duration_ms: FROST_DURATION_MS,
            form: PotionForm::Drink,
            extended: false,
        })
    );

    // 存档往返。
    let enc = frost_stand.encode();
    assert_eq!(BrewingStand::decode(&enc), Some(frost_stand));

    // 迅捷链路：延长、强化、发酵反转、喷溅、滞留。
    let speed = brew_step(BrewBottle::Awkward, "fiber").unwrap();
    assert_eq!(
        speed,
        BrewBottle::Potion {
            effect: effect_code::SPEED,
            amplifier: 0,
            duration_ms: DEFAULT_DURATION_MS,
            form: PotionForm::Drink,
            extended: false,
        }
    );
    let ext = brew_step(speed, "signal_wire").unwrap();
    assert!(matches!(
        ext,
        BrewBottle::Potion {
            duration_ms: EXTENDED_DURATION_MS,
            extended: true,
            ..
        }
    ));
    let strong = brew_step(speed, "glow_dust").unwrap();
    assert!(matches!(
        strong,
        BrewBottle::Potion {
            amplifier: 1,
            duration_ms: STRONG_DURATION_MS,
            ..
        }
    ));
    let slow = brew_step(speed, "ferment_paste").unwrap();
    assert!(matches!(
        slow,
        BrewBottle::Potion {
            effect: effect_code::SLOWNESS,
            ..
        }
    ));
    let splash = brew_step(speed, "burst_powder").unwrap();
    assert!(matches!(
        splash,
        BrewBottle::Potion {
            form: PotionForm::Splash,
            ..
        }
    ));
    let linger = brew_step(splash, "mist_essence").unwrap();
    assert_eq!(
        linger,
        BrewBottle::Potion {
            effect: effect_code::SPEED,
            amplifier: 0,
            duration_ms: DEFAULT_DURATION_MS / LINGERING_TIME_DIV,
            form: PotionForm::Lingering,
            extended: false,
        }
    );
    assert_eq!(BrewBottle::decode(&linger.encode()), Some(linger));
}

#[test]
fn cauldron_handles_water_lava_snow_washing_dripstone_and_arrow_tipping() {
    let mut c = Cauldron::new();
    assert_eq!(c.comparator_signal(), 0);

    // 桶装水、瓶取水、灭火与漂洗染色护甲/旗帜。
    assert_eq!(c.use_bucket("bucket_water"), Some("bucket"));
    assert_eq!(c.comparator_signal(), 3);
    assert_eq!(c.fill_bottle(), Some(BrewBottle::Water));
    assert_eq!(c.comparator_signal(), 2);
    assert!(c.extinguish_fire());
    assert_eq!(c.comparator_signal(), 1);
    assert_eq!(
        c.wash_item("base:leather_tunic_red").as_deref(),
        Some("base:leather_tunic")
    );
    assert_eq!(c.contents, CauldronContents::Empty);

    // 熔岩与细雪互转。
    assert_eq!(c.use_bucket("bucket_lava"), Some("bucket"));
    assert_eq!(c.comparator_signal(), 3);
    assert_eq!(c.use_bucket("bucket"), Some("bucket_lava"));
    assert_eq!(c.use_bucket("powder_snow_bucket"), Some("bucket"));
    assert_eq!(c.use_bucket("bucket"), Some("powder_snow_bucket"));

    // 滴水石缓慢滴落水与熔岩。
    assert!(!c.drip_tick(DRIP_WATER_MS / 2, DripSource::Water));
    assert!(c.drip_tick(DRIP_WATER_MS / 2, DripSource::Water));
    assert_eq!(c.contents, CauldronContents::Water { level: 1 });
    assert_eq!(c.fill_bottle(), Some(BrewBottle::Water));
    assert!(c.drip_tick(DRIP_LAVA_MS, DripSource::Lava));
    assert_eq!(c.contents, CauldronContents::Lava);

    // 药水倒入锅中并浸渍普通箭得到药箭。
    let mut pc = Cauldron::new();
    let frost = BrewBottle::Potion {
        effect: effect_code::FROSTBITE,
        amplifier: 0,
        duration_ms: FROST_DURATION_MS,
        form: PotionForm::Drink,
        extended: false,
    };
    assert!(pc.pour_bottle(frost));
    assert!(pc.pour_bottle(frost));
    assert_eq!(pc.comparator_signal(), 2);
    let enc = pc.encode();
    assert_eq!(Cauldron::decode(&enc), Some(pc.clone()));
    assert_eq!(pc.tip_arrows("arrow_flint", 20), Some((20, frost)));
    assert_eq!(pc.contents, CauldronContents::Empty);
}
