//! 轻量版的可达性：在服务端的完整玩法包上装配轻量版配方，核对各阶段做得出什么。

use mw_items::{ItemRegistry, RecipeRegistry};
use mw_packs::survival::{reachable_from, HOME_RAW, VAULT_RAW};
use std::collections::BTreeSet;

/// 轻量版在全部内置玩法包上装配出的物品和配方。
fn light_build() -> (ItemRegistry, RecipeRegistry) {
    let mut ordered = mw_packs::builtin().manifests();
    ordered.extend(mw_packs::Edition::Light.manifest());
    super::build(&mw_runtime::PackPlan { ordered }).unwrap()
}

/// 轻量版里从本土原料和库网矿出发、只用 `allowed` 准许的工位拿得到的物品键。
fn light_reach(allowed: impl Fn(&str) -> bool) -> BTreeSet<String> {
    let (items, recipes) = light_build();
    let raw = HOME_RAW
        .split_whitespace()
        .chain(VAULT_RAW.split_whitespace());
    reachable_from(&items, &recipes, raw, allowed).unwrap()
}

/// 二档及以上的设备，工位名以 `_t2` 到 `_t7` 结尾。
fn second_tier_or_later(station: &str) -> bool {
    (2..=7).any(|t| station.ends_with(&format!("_t{t}")))
}

/// 第一章：不碰二档以上设备，就能凑齐自动下单的全套。
#[test]
fn first_chapter_reaches_auto_ordering() {
    let have = light_reach(|station| !second_tier_or_later(station));
    for key in [
        "generator",
        "cable",
        "crusher",
        "press",
        "vault_silicon",
        "vault_stamper",
        "vault_charger",
        "vault_hub_core",
        "vault_rack",
        "vault_disk_1",
        "vault_term_craft",
        "vault_term_card",
        "vault_assembler",
        "vault_port_feed",
        "vault_proc_core_t1",
    ] {
        assert!(have.contains(key), "第一章做不出 {key}");
    }
    assert!(!have.contains("boule_silicon"), "不该依赖四档电解槽");
}

/// 发电机一做出来就能接线：开局的电机和电缆只用铁和铜，不绕去做黄铜。
#[test]
fn first_power_needs_no_brass() {
    let (items, recipes) = light_build();
    for key in ["generator", "cable"] {
        let makers = recipes.makers(items.id(key).unwrap());
        assert!(!makers.is_empty(), "{key} 没有配方");
        for stack in makers.iter().flat_map(|r| r.ingredients()) {
            let used = &items.get(stack.item).key;
            assert!(!used.contains("brass"), "{key} 用了 {used}");
        }
    }
}

/// 第一次自动下单不等芯片：编样板终端、装配机和供料口只用库网自己的料。
#[test]
fn first_order_needs_no_chip() {
    let (items, recipes) = light_build();
    let chip = items.id("ic_g2").unwrap();
    for key in ["vault_term_card", "vault_assembler", "vault_port_feed"] {
        let makers = recipes.makers(items.id(key).unwrap());
        assert!(!makers.is_empty(), "{key} 没有配方");
        let waits = makers
            .iter()
            .all(|r| r.ingredients().iter().any(|stack| stack.item == chip));
        assert!(!waits, "{key} 还要成品芯片");
    }
}
