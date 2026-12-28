//! 站点页：放下终端后有页面，按钮改变状态，拆除后页面消失，存读后仍在。
use super::flower_kit::{act, give, page, press, value, INSERT, TAKE};
use crate::kit::run_ms;
use crate::{view, world, World};
use mw_net_glue::Stepper;
use mw_play::SiteValue;
use mw_world::BlockPos;

/// 站点放的那一格。
const AT: [i32; 3] = [2, 0, 0];

fn site(b: &Stepper) -> BlockPos {
    b.at(AT[0], AT[1], AT[2])
}

/// 放下 `block`，走几拍让站点建起来。
fn put(b: &mut Stepper, block: &str) {
    b.set(AT, block).unwrap();
    run_ms(b, 250);
}

fn key(v: &'static str) -> Option<SiteValue> {
    Some(SiteValue::Key(v.into()))
}

fn text(v: &str) -> Option<SiteValue> {
    Some(SiteValue::Text(v.into()))
}

#[test]
fn terminal_page_appears_persists_and_disappears() {
    let World {
        mut bench,
        dir,
        _tmp,
    } = world(937);
    let p = site(&bench);
    assert!(page(&mut bench, p).is_none());
    put(&mut bench, "base:gene_bank_t2");
    let shown = page(&mut bench, p).expect("终端应有页面");
    assert_eq!(shown.kind, "lab");
    // 新站点：实验台空闲，培养罐还没接种所以停机。
    assert_eq!(value(&mut bench, p, "lab"), key("idle"));
    assert_eq!(value(&mut bench, p, "vat"), key("stalled"));
    press(&mut bench, p, "nutrient_on");
    bench.close(&dir).unwrap();
    let mut bench = Stepper::open(&dir, view()).unwrap();
    run_ms(&mut bench, 250);
    assert!(page(&mut bench, p).is_some(), "读档后站点仍在");
    put(&mut bench, "base:air");
    assert!(page(&mut bench, p).is_none());
}

#[test]
fn farm_machines_have_pages_and_buttons_work() {
    let mut w = world(938);
    let b = &mut w.bench;
    let p = site(b);
    put(b, "base:farm_manager_t2");
    give(b, "farm_module_crop_t2", 1);
    act(b, p, INSERT, "farm_module_crop_t2", 1);
    b.until("模块离开背包", |b| {
        b.count("farm_module_crop_t2") == 0
    })
    .unwrap();
    press(b, p, "zone0");
    run_ms(b, 150);
    assert_eq!(value(b, p, "farm_zone0"), key("crop_wheat"));
    // 拆下的模块经出货盘回到背包。
    press(b, p, "remove_module");
    run_ms(b, 1250);
    act(b, p, TAKE, "farm_module_crop_t2", 1);
    b.until("模块回到背包", |b| {
        b.count("farm_module_crop_t2") == 1
    })
    .unwrap();
    put(b, "base:air");
    put(b, "base:nursery_t2");
    press(b, p, "water");
    run_ms(b, 150);
    assert_eq!(value(b, p, "farm_water"), text("4"));
}

#[test]
fn research_board_page_names_the_sample_it_wants() {
    let mut w = world(939);
    let b = &mut w.bench;
    let p = site(b);
    put(b, "base:compute_rack");
    assert_eq!(page(b, p).unwrap().kind, "industry_research");
    // 还没做任何研究时列出各分支的头一项和它要的样品。
    let wanted: Vec<SiteValue> = page(b, p)
        .unwrap()
        .rows
        .into_iter()
        .filter(|(k, _)| k == "ir_next")
        .map(|(_, v)| v)
        .collect();
    assert_eq!(
        wanted,
        [
            "铬粉挤杆（放入铬杆，研究台 5 档起）",
            "琥珀金直拉丝（放入琥珀金线，研究台 5 档起）",
            "不锈钢粉压板（放入不锈钢板，研究台 5 档起）",
            "钛粉压板（放入钛板，研究台 5 档起）",
        ]
        .map(|v| SiteValue::Text(v.into()))
    );
    assert_eq!(value(b, p, "ir_job"), key("empty"));
}

#[test]
fn greenhouse_page_plants_the_chosen_crop() {
    let mut w = world(939);
    let b = &mut w.bench;
    let p = site(b);
    put(b, "base:greenhouse_t3");
    for button in ["next_crop", "plant"] {
        assert_eq!(page(b, p).expect("应有页面").kind, "greenhouse_t3");
        press(b, p, button);
        run_ms(b, 50);
    }
    assert_eq!(value(b, p, "farm_choice"), key("crop_rye"));
    assert_eq!(value(b, p, "farm_slots"), text("1 / 8"));
    // 气候平移按钮：按一次温度加一档，到上限后不再给“调暖”。
    press(b, p, "warmer");
    run_ms(b, 250);
    assert_eq!(value(b, p, "farm_shift"), text("+1 / +0"));
    assert!(!page(b, p)
        .unwrap()
        .actions
        .iter()
        .any(|a| a.key == "warmer"));
}

/// 出货盘里现在能取的东西。
fn takeable(b: &mut Stepper, p: BlockPos) -> Option<(String, u32)> {
    page(b, p)
        .expect("应有页面")
        .actions
        .iter()
        .find_map(|a| mw_play::parse_take(&a.key).map(|(i, n)| (i.to_owned(), n)))
}

#[test]
fn greenhouse_produce_can_be_taken_into_the_bag() {
    let mut w = world(940);
    let b = &mut w.bench;
    let p = site(b);
    put(b, "base:greenhouse_t3");
    for button in ["fertilize", "irrigate", "plant"] {
        press(b, p, button);
        run_ms(b, 50);
    }
    let mut got = None;
    for _ in 0..2000 {
        run_ms(b, 5000);
        got = takeable(b, p);
        if got.is_some() {
            break;
        }
    }
    let (item, n) = got.expect("成熟后应能取出");
    assert_eq!(item, "produce_wheat");
    act(b, p, TAKE, &item, n);
    b.until("收成进背包", |b| b.count(&item) == n).unwrap();
    assert_eq!(takeable(b, p), None);
    // 种子往返：背包里存进种子库一粒，再取出一粒经出货盘拿回来。
    give(b, "seed_wheat", 1);
    act(b, p, INSERT, "seed_wheat", 1);
    b.until("种子离开背包", |b| b.count("seed_wheat") == 0)
        .unwrap();
    press(b, p, "unbank");
    run_ms(b, 1250);
    act(b, p, TAKE, "seed_wheat", 1);
    b.until("种子回到背包", |b| b.count("seed_wheat") == 1)
        .unwrap();
}

#[test]
fn a_hall_terminal_in_the_open_says_the_shell_is_not_closed() {
    let mut w = world(940);
    let b = &mut w.bench;
    let p = site(b);
    put(b, "base:plant_terminal_wafer");
    assert_eq!(page(b, p).expect("终端应有页面").kind, "plant");
    assert_eq!(value(b, p, "plant_state"), key("plant_open"));
    put(b, "base:air");
    assert!(page(b, p).is_none());
}
