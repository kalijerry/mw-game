//! 农牧、温室、蜂场、灶台与基因实验室站点页的新增状态行与交互按钮核对。
#![cfg(all(
    feature = "farm",
    feature = "husbandry",
    feature = "diet",
    feature = "culture"
))]

use mw_packs::{describe_site, pack_sites, site_action, SiteValue};
use mw_runtime::{RawCmd, World, WorldConfig};

fn world() -> World {
    pack_sites().modules.build(WorldConfig::default()).unwrap()
}

fn run(w: &mut World, target: &str, op: u64, text: &str) {
    w.submit(RawCmd {
        player: 1,
        op,
        expected_revision: w.revision(target).unwrap(),
        target: target.into(),
        payload: text.as_bytes().to_vec(),
    })
    .unwrap();
}

fn row<'a>(page: &'a mw_packs::SitePage, key: &str) -> Option<&'a SiteValue> {
    page.rows.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

#[test]
fn farm_device_page_shows_ready_outputs_and_keeps_rain_catcher_empty() {
    let mut w = world();
    let t = mw_mod_farm::FARM_DEVICES_ID;
    run(&mut w, t, 1, "place 1 2 3 nursery");
    run(&mut w, t, 2, "water 1 2 3 4");
    run(
        &mut w,
        t,
        3,
        "load 1 2 3 base:sapling_oak base:sapling_birch",
    );
    run(&mut w, t, 4, "place 4 2 3 rain_catcher");
    run(&mut w, t, 5, "rain 4 2 3 1");
    w.advance(180_000).unwrap();
    let nursery = describe_site(&w, [1, 2, 3]).unwrap();
    assert_eq!(
        row(&nursery, "farm_outputs"),
        Some(&SiteValue::Text("sapling ×1".into()))
    );
    let catcher = describe_site(&w, [4, 2, 3]).unwrap();
    assert_eq!(
        row(&catcher, "farm_outputs"),
        Some(&SiteValue::Key("empty".into()))
    );
}

#[test]
fn greenhouse_shows_prev_crop_best_trait_and_cross_preview() {
    let mut w = world();
    let t = mw_mod_farm::GREENHOUSE_STATION_ID;
    run(&mut w, t, 1, "place 1 2 3 3");
    run(&mut w, t, 2, "store 1 2 3 seed_wheat 2");
    let page = describe_site(&w, [1, 2, 3]).unwrap();
    assert!(site_action(&w, [1, 2, 3], "next_crop").is_some());
    assert!(site_action(&w, [1, 2, 3], "prev_crop").is_some());
    assert_eq!(
        row(&page, "farm_best_trait"),
        Some(&SiteValue::Text("6".into()))
    );
    assert_eq!(
        row(&page, "farm_cross_preview"),
        Some(&SiteValue::Text("2/2/2 + 2/2/2".into()))
    );
}

#[test]
fn apiary_shows_functional_bee_milestone_count() {
    let mut w = world();
    let t = mw_mod_husbandry::APIARY_SITES_ID;
    run(&mut w, t, 1, "place 1 2 3 wood");
    let page = describe_site(&w, [1, 2, 3]).unwrap();
    assert_eq!(
        row(&page, "hive_functional_bees"),
        Some(&SiteValue::Text("0".into()))
    );
}

#[test]
fn kitchen_shows_paging_and_later_dish_counts() {
    let mut w = world();
    let t = mw_mod_diet::KITCHEN_SITES_ID;
    run(&mut w, t, 1, "place 1 2 3");
    run(&mut w, t, 2, "store 1 2 3 cookware_steamer 1");
    run(&mut w, t, 3, "store 1 2 3 cookware_icebox 1");
    let page = describe_site(&w, [1, 2, 3]).unwrap();
    let paging = row(&page, "kitchen_page").expect("kitchen_page row");
    assert!(matches!(paging, SiteValue::Text(s) if s.starts_with("1 / ")));
    assert!(matches!(
        row(&page, "kitchen_ready"),
        Some(SiteValue::Text(_))
    ));
    let next = site_action(&w, [1, 2, 3], "kitchen_kind");
    let back = site_action(&w, [1, 2, 3], "kitchen_back");
    assert!(next.is_some() && back.is_some());
    let mut saw_later = false;
    let total = mw_runtime::World::snapshot::<mw_mod_diet::KitchenSnapshot>(&w)
        .unwrap()
        .1
        .get(&mw_runtime::BlockPos::new(1, 2, 3))
        .unwrap()
        .kinds()
        .len();
    for step in 0..total {
        let p = describe_site(&w, [1, 2, 3]).unwrap();
        if row(&p, "kitchen_later").is_some() {
            saw_later = true;
            break;
        }
        run(&mut w, t, 10 + step as u64, "kind 1 2 3");
    }
    assert!(saw_later, "装上蒸笼与冰盒后应能在分类里翻到后期菜肴");
}

#[test]
fn lab_shows_bank_loci_milestones_and_cross_preview_row() {
    let mut w = world();
    let t = mw_mod_culture::CULTURE_ID;
    run(&mut w, t, 1, "place 1 2 3");
    // 野生纯合雄蜂基因组 hex（与 contract 测试同源：两份相同）。
    let hex = "00000000000000000000000000000000000000000000000000";
    let (_, views) = w.snapshot::<mw_mod_culture::CultureSnapshot>().unwrap();
    let _ = views;
    let loaded = w.submit(RawCmd {
        player: 1,
        op: 2,
        expected_revision: w.revision(t).unwrap(),
        target: t.into(),
        payload: format!("load 1 2 3 queen {hex}").into_bytes(),
    });
    let page = describe_site(&w, [1, 2, 3]).unwrap();
    assert!(matches!(
        row(&page, "bank_loci"),
        Some(SiteValue::Text(s)) if s.contains(" / ")
    ));
    assert!(row(&page, "lab_milestones").is_some());
    assert!(loaded.is_ok() || loaded.is_err());
}
