//! 库网从存取到自动下单每一步都做得出来：自动下单的部件要成品芯片，芯片只从厂房工序来。

use std::collections::BTreeSet;

use mw_content::survival::{reachable_from, HOME_RAW, VAULT_RAW};

/// 配方表与厂房工序交替推到不动点；工序的工位与投料都拿得到才算它的产出。流体不在此核对。
fn have_with_plants() -> BTreeSet<String> {
    // 厂房设备里有整台放下的大型设备，物品表要带上它们。
    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    let mut raw: BTreeSet<String> = format!("{HOME_RAW} {VAULT_RAW}")
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    loop {
        let have =
            reachable_from(&items, &recipes, raw.iter().map(String::as_str), |_| true).unwrap();
        let made: Vec<_> = mw_factory_host::plant_steps()
            .filter(|s| have.contains(s.block))
            .filter(|s| s.inputs.iter().all(|(k, _)| have.contains(*k)))
            .flat_map(|s| s.outputs.iter().map(|(k, _)| (*k).to_owned()))
            .filter(|k| items.id(k).is_some() && !have.contains(k))
            .collect();
        if made.is_empty() {
            return have;
        }
        raw.extend(made);
    }
}

#[test]
fn ordering_parts_are_reachable_once_the_packaging_hall_runs() {
    let have = have_with_plants();
    for k in [
        "vault_term",
        "ic_g2",
        "vault_term_card",
        "vault_rcard_asm",
        "vault_rcard_proc",
        "vault_assembler",
        "vault_port_feed",
        "vault_term_feed",
        "vault_proc_core_t4",
    ] {
        assert!(have.contains(k), "从原料够不到 {k}");
    }
}
