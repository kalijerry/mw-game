//! 生物制造和神经处理器：从锯末和氨走到处理器；神经处理器只是省电路的另一条路，不是必经。

use std::collections::BTreeSet;

use mw_content::survival::{reachable_from, FAR_RAW, HOME_RAW, PLANT_CHIPS, SITE_RAW, VAULT_RAW};

/// 厂房工序的产物不在配方表里，这里直接给出；别的工厂给的料在分阶段清单里。
const BIO_PLANT: [&str; 6] = [
    // 成品芯片出自封装厂。
    "ic_g3",
    // 耐热膜从原油来，原油是世界里抽的流体，这份模型不算。
    "polyimide_film",
    "industrial_strain",
    "enzyme_prep",
    "neural_tissue",
    "server_node",
];

fn reach(extra: &[&str]) -> BTreeSet<String> {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    let raw = [HOME_RAW, VAULT_RAW, FAR_RAW, SITE_RAW, PLANT_CHIPS];
    let raw = raw
        .iter()
        .flat_map(|g| g.split_whitespace())
        .chain(extra.iter().copied());
    reachable_from(&items, &recipes, raw, |_| true).unwrap()
}

#[test]
fn the_bio_line_is_reachable_without_bees_or_farming() {
    let all = reach(&BIO_PLANT);
    for k in [
        "bioplastic_resin",
        "gel_scaffold",
        "electrode_array",
        "processor_schedule",
        "processor_vision",
        "processor_predict",
        "dc_rack_neural",
        "dc_rack_predictive",
        "pcb_tester_neural",
    ] {
        assert!(all.contains(k), "{k} 做不出来");
    }
}

/// 调度控制器原来的做法还在：没有神经处理器也做得出。
#[test]
fn neural_processors_are_never_the_only_way() {
    let without = reach(&[]);
    assert!(!without.contains("processor_schedule"));
    assert!(without.contains("dispatch_controller"));
}
