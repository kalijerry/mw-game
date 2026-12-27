//! 任何一组做法按任何比例开工，都不能让东西凭空变多：拆解、回炉、副产物回收加起来
//! 只能收回一部分。两个版本分别查，合成格与机器配方、流体配方、整厂工序一起算。
//!
//! 能耗不计。只在玩法规则里、不走配方数据的加工不在内。
#![cfg(feature = "factory")]

mod flows;
mod search;

use flows::{flows, Flow};
use mw_packs::Edition;
use search::gaining_sets;

#[test]
fn nothing_multiplies() {
    let mut bad = Vec::new();
    for edition in Edition::ALL {
        let found = gaining_sets(&flows(edition));
        bad.extend(found.into_iter().map(|s| format!("{}\n{s}", edition.id())));
    }
    assert!(bad.is_empty(), "这样开工会凭空变多：\n{}", bad.join("\n"));
}

fn step(inputs: &[(&str, u32)], outputs: &[(&str, u32)]) -> Flow {
    let own = |l: &[(&str, u32)]| l.iter().map(|&(k, n)| (k.to_owned(), n)).collect();
    Flow {
        how: "试".to_owned(),
        inputs: own(inputs),
        outputs: own(outputs),
    }
}

#[test]
fn the_search_reports_loops_that_gain() {
    let water = step(&[], &[("~water", 1_000)]);
    let refine = step(
        &[("ingot", 8), ("~water", 1_000)],
        &[("cathode", 8), ("slime", 1)],
    );
    let back = step(&[("cathode", 1)], &[("ingot", 1)]);
    // 铜一点没少，还多出一份泥。
    let all = [water, refine, back];
    assert_eq!(gaining_sets(&all).len(), 1);
    // 两样料一起投的环也要报出来。
    let join = step(&[("a", 1), ("b", 1)], &[("c", 1)]);
    let split = step(&[("c", 1)], &[("a", 1), ("b", 2)]);
    assert_eq!(gaining_sets(&[join, split]).len(), 1);
}

#[test]
fn the_search_passes_a_lossy_loop() {
    let refine = step(&[("ingot", 8)], &[("cathode", 7), ("slime", 1)]);
    let back = step(&[("cathode", 1)], &[("ingot", 1)]);
    assert!(gaining_sets(&[refine, back]).is_empty());
}

#[test]
fn a_reused_carrier_mines_but_never_multiplies() {
    let sea = step(&[], &[("~bittern", 1_000)]);
    let load = step(
        &[("li_sorbent", 1), ("~bittern", 1_000)],
        &[("li_sorbent_loaded", 1)],
    );
    let wash = step(
        &[("li_sorbent_loaded", 1)],
        &[("li_sorbent", 1), ("~lithium_brine", 500)],
    );
    assert!(gaining_sets(&[sea, load, wash]).is_empty());
    let grow = step(&[("li_sorbent", 1)], &[("li_sorbent", 2)]);
    assert_eq!(gaining_sets(&[grow]).len(), 1);
}
