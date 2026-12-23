//! 析谐炉：贴着线缆、发电机有燃料才析谐；祭台仪式催长小麦。
use super::fac_kit::{act, fill_box, give, page, press, FUEL, INSERT, TAKE};
use crate::kit::run_ms;
use crate::world;
use mw_net_glue::Stepper;
use mw_play::SiteValue;
use mw_world::BlockPos;

fn state(b: &mut Stepper, p: BlockPos) -> String {
    let page = page(b, p);
    match page.rows.iter().find(|(k, _)| k == "furnace") {
        Some((_, SiteValue::Key(k))) => k.to_string(),
        other => panic!("没有状态行：{other:?}"),
    }
}

#[test]
fn runs_only_on_grid_power() {
    let mut w = world(941);
    let b = &mut w.bench;
    let p = b.at(2, 0, 0);
    let generator = b.at(2, 0, 2);
    b.set([2, 0, 0], "base:essence_furnace").unwrap();
    run_ms(b, 500);

    for (name, n) in [
        ("coal", 8),
        ("log", 3),
        ("iron_ingot", 3),
        ("quartz", 1),
        ("glass", 2),
    ] {
        give(b, name, n);
    }
    act(b, p, INSERT, "coal", 2);
    run_ms(b, 10_000);
    assert_eq!(state(b, p), "no_power");

    b.set([2, 0, 1], "base:cable").unwrap();
    b.set([2, 0, 2], "base:generator").unwrap();
    run_ms(b, 500);
    let coal = b.count("coal");
    act(b, generator, FUEL, "coal", 4);
    b.until("四块煤进了油箱", |b| b.count("coal") + 4 == coal)
        .unwrap();
    run_ms(b, 12_000);
    assert_eq!(state(b, p), "idle");
    let tanks: Vec<_> = page(b, p)
        .rows
        .iter()
        .filter(|(k, _)| k == "tank")
        .map(|(_, v)| format!("{v:?}"))
        .collect();
    assert!(tanks.iter().any(|t| t.contains("12")), "{tanks:?}");

    infuse(b, p);
}

/// 析谐炉贴着注谐台：炉里的谐质自动流过去，做出共振晶。
fn infuse(b: &mut Stepper, furnace: BlockPos) {
    let table = b.at(2, 0, -1);
    b.set([2, 0, -1], "base:infusion_table_t1").unwrap();
    run_ms(b, 500);
    for item in ["quartz", "glass", "glass"] {
        act(b, table, INSERT, item, 1);
    }
    press(b, table, "infuse_resonance_crystal");
    for item in ["log", "iron_ingot"] {
        act(b, furnace, INSERT, item, 3);
        run_ms(b, 20_000);
    }
    let (item, n) = page(b, table)
        .actions
        .iter()
        .find_map(|a| mw_play::parse_take(&a.key))
        .map(|(i, n)| (i.to_owned(), n))
        .expect("共振晶应在出货盘");
    assert_eq!((item.as_str(), n), ("resonance_crystal", 1));
    act(b, table, TAKE, &item, n);
    b.until("成品进背包", |b| b.count(&item) == n).unwrap();
}

/// 祭台扫到周围植物后回储量，生长仪式把半径内的小麦催长一阶。
#[test]
fn growth_ritual_advances_nearby_wheat() {
    let mut w = world(944);
    let b = &mut w.bench;
    // 祭台在出生点东边两格，半径 3 的法阵整个落在这块台面上。
    fill_box(b, [-1, 5], [-1, -1], [-3, 3], "base:stone");
    fill_box(b, [-1, 5], [0, 1], [-3, 3], "base:air");
    let p = b.at(2, 0, 0);
    b.set([2, 0, 0], "base:ritual_altar").unwrap();
    // 六株花和三块小麦：评分 6×3 + 3×2 = 24，上限 2400。没有树干的树叶会自己消失，不用它。
    for x in 1..=3 {
        for z in 1..=2 {
            b.set([x, -1, z], "base:grass").unwrap();
            b.set([x, 0, z], "base:flower_red").unwrap();
        }
    }
    let wheat = [1, 2, 3].map(|x| b.at(x, 0, -2));
    for x in 1..=3 {
        b.set([x, 0, -2], "base:crop_wheat_s1").unwrap();
    }
    // 半径 3 的法阵：到祭台的距离四舍五入等于 3 的一圈。
    for x in -3i32..=3 {
        for z in -3i32..=3 {
            if f64::from(x * x + z * z).sqrt().round() == 3.0 {
                b.set([2 + x, 0, z], "base:ritual_circle_mark").unwrap();
            }
        }
    }
    give(b, "herb_bundle", 1);
    run_ms(b, 100_000);
    act(b, p, INSERT, "herb_bundle", 1);
    press(b, p, "rite_grow");
    run_ms(b, 5_000);
    let s2 = b.block_id("base:crop_wheat_s2");
    for at in wheat {
        b.sync(at).unwrap();
        assert_eq!(b.game.block(at), Some(s2), "{at:?}");
    }
}
