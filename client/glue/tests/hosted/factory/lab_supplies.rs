//! 基因实验室从背包收耗材：接种、放蜂蜜，培养罐自行产出。
use super::flower_kit::{act, give, page, press, value, CONFIGURE, INSERT};
use crate::kit::{fill, run_ms};
use crate::world;
use mw_net_glue::{Stepper, Window};
use mw_play::SiteValue;
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;

fn lab(b: &mut Stepper) -> BlockPos {
    // 实验室按电网供电：贴一段线缆接一台燃料炉，燃料从旁边箱子来。
    b.set([1, 0, -2], "base:chest").unwrap();
    let at = b.at(1, 0, -2);
    for _ in 0..20 {
        fill(b, at, "straw", 64);
    }
    b.set([2, 0, -1], "base:cable").unwrap();
    b.set([2, 0, -2], "base:chaff_burner").unwrap();
    b.set([2, 0, 0], "base:gene_bank_t2").unwrap();
    // 接种要培养罐，取样要取样台。
    b.set([3, 0, 0], "base:culture_vat_t3").unwrap();
    b.set([1, 0, 0], "base:sampler_t2").unwrap();
    // 终端每 5 秒看一次周围。
    run_ms(b, 5500);
    b.at(2, 0, 0)
}

fn bag_is_empty(b: &Stepper) -> bool {
    (0..b.inv.inv.len()).all(|i| b.inv.inv.get(i).is_none())
}

/// 从背包放酶菌菌种和蜂蜜，培养罐自己产出提取液（水走管路）。
#[test]
fn lab_takes_supplies_from_the_bag_and_the_vat_runs() {
    let mut w = world(941);
    let b = &mut w.bench;
    let p = lab(b);
    for (key, n) in [("strain_enzyme", 1), ("honey", 4)] {
        give(b, key, n);
    }
    for (key, n) in [("strain_enzyme", 1), ("honey", 4)] {
        let button = format!("put:{key}:{n}");
        let actions = page(b, p).expect("应有页面").actions;
        assert!(actions.iter().any(|a| a.key == button), "缺按钮 {button}");
        act(b, p, INSERT, key, n);
        run_ms(b, 50);
    }
    b.until("耗材离开背包", |b| bag_is_empty(b)).unwrap();
    let extracted = |b: &mut Stepper| matches!(value(b, p, "stock"), Some(SiteValue::Text(t)) if t.contains("fluid_extract"));
    for _ in 0..200 {
        run_ms(b, 5000);
        if extracted(b) {
            break;
        }
    }
    assert!(extracted(b), "{:?}", value(b, p, "stock"));
}

/// 把背包里除 `keep` 以外的东西整格移进 `at` 的箱子。
fn stash_all_but(b: &mut Stepper, at: BlockPos, keep: &str) {
    let keep = b.items.id(keep).unwrap();
    for i in 0..b.inv.inv.len() {
        let Some(stack) = b.inv.inv.get(i) else {
            continue;
        };
        if stack.item == keep {
            continue;
        }
        let op = SlotOp {
            region: Region::Player,
            kind: KIND_QUICK,
            slot: i as u16,
            slot2: 0,
            button: 0,
            count: stack.count,
        };
        b.slots(Window::Container([at.x, at.y, at.z]), &[op])
            .unwrap();
        b.until("移进箱子", |b| b.inv.inv.get(i).is_none()).unwrap();
    }
}

/// 蜂王放进实验室、取样一个位点、再原样取回背包。
#[test]
fn lab_samples_a_queen_from_the_bag_and_returns_her() {
    let mut w = world(942);
    let b = &mut w.bench;
    let p = lab(b);
    // 菌落越大每批用料越多（每 40 个活菌 2 份蜂蜜），所以多放几次。
    let supplies = [("strain_enzyme", 1)];
    for (key, n) in supplies.into_iter().chain([("honey", 4); 8]) {
        give(b, key, n);
        act(b, p, INSERT, key, n);
        b.until("耗材离开背包", |b| b.count(key) == 0).unwrap();
    }
    // 一次取样要 4 份提取液。
    let extract = |b: &mut Stepper| match value(b, p, "stock") {
        Some(SiteValue::Text(t)) => t
            .split("fluid_extract ×")
            .nth(1)
            .and_then(|n| n.split('，').next()?.parse::<u32>().ok())
            .unwrap_or(0),
        _ => 0,
    };
    for _ in 0..200 {
        run_ms(b, 5000);
        if extract(b) >= 4 {
            break;
        }
    }
    assert!(extract(b) >= 4, "{:?}", value(b, p, "stock"));
    // 用取巢勺从野生蜂巢收一只真实的蜂王个体，别的东西收进箱子。
    b.set([-2, 0, 0], "base:chest").unwrap();
    b.set([-2, 1, -2], "base:wild_hive_frost").unwrap();
    b.hold("tool_hive_scoop", 1).unwrap();
    b.aim([-1.5, 1.5, -1.5]);
    b.click().unwrap();
    b.until("收到蜂王", |b| b.count("bee_queen") == 1).unwrap();
    let chest = b.at(-2, 0, 0);
    stash_all_but(b, chest, "bee_queen");
    let queen = b.inv.inv.slots().iter().flatten().next().copied().unwrap();
    act(b, p, CONFIGURE, "specimen:specimen_queen", 1);
    b.until("蜂王离开背包", |b| {
        b.inv.inv.slots().iter().flatten().next().is_none()
    })
    .unwrap();
    run_ms(b, 50);
    assert_eq!(
        value(b, p, "specimen"),
        Some(SiteValue::Key("queen".into()))
    );
    press(b, p, "sample_work");
    run_ms(b, 150_000);
    assert!(
        matches!(value(b, p, "bank"), Some(SiteValue::Text(t)) if t.starts_with("1 /")),
        "{:?}",
        value(b, p, "bank")
    );
    act(b, p, CONFIGURE, "specimen:specimen_take", 1);
    b.until("蜂王应回到背包", |b| b.count("bee_queen") == 1)
        .unwrap();
    let back = (0..b.inv.inv.len())
        .filter_map(|i| b.inv.inv.get(i))
        .find(|s| s.item == queen.item)
        .expect("蜂王应回到背包");
    assert_eq!(back, queen);
}
