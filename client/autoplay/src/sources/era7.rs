//! 时代 7 补齐来源：远外域钨矿远行采集与二代芯片（`ic_g2`）厂房工序链。
//!
//! 远外域钨矿依据 `crates/mw-content/src/survival.rs` 的 `FAR_RAW` 与 `crate::voyage::FAR_ORE_TUNGSTEN`；
//! 半导体厂与封装厂工序依据 `crates/mw-factory-host/src/plants/silicon.rs` 与 `pack.rs`。

use crate::know::{How, Way};
use crate::voyage::{FAR_ORE_TUNGSTEN, VOYAGE_CONSOLE};
use mw_items::ItemRegistry;
use std::collections::BTreeMap;

/// 远外域单次采回钨矿的粗估耗时（秒），仅用于规划排序。
const FAR_MINE_SECS: f64 = 180.0;

/// 厂房工序条目（工位、配方键、物品/流体输入、产出物品、产出数量、工时秒）。
struct PlantStep {
    station: &'static str,
    id: &'static str,
    items_in: &'static [(&'static str, u32)],
    fluids_in: &'static [(&'static str, u32)],
    out: &'static str,
    count: u32,
    secs: f64,
}

/// 二代芯片（`ic_g2`）主线厂房工序（与 `mw-factory-host` 半导体厂/封装厂规则一致）。
const CHIP_G2_STEPS: &[PlantStep] = &[
    PlantStep {
        station: "wafer_saw_t5",
        id: "plant:wafer:saw_t5",
        items_in: &[("boule_silicon", 1)],
        fluids_in: &[],
        out: "wafer_blank",
        count: 4,
        secs: 6.0,
    },
    PlantStep {
        station: "wafer_cleaner_t5",
        id: "plant:wafer:cleaner_t5",
        items_in: &[("wafer_blank", 4)],
        fluids_in: &[("distilled_water", 200)],
        out: "wafer_clean",
        count: 4,
        secs: 8.0,
    },
    PlantStep {
        station: "wafer_implanter_t5",
        id: "plant:wafer:implanter_t5",
        items_in: &[("wafer_clean", 2)],
        fluids_in: &[],
        out: "wafer_doped",
        count: 2,
        secs: 8.0,
    },
    PlantStep {
        station: "film_coater_t5",
        id: "plant:wafer:film_coater_t5",
        items_in: &[("wafer_doped", 4)],
        fluids_in: &[("oxygen", 100)],
        out: "wafer_filmed",
        count: 4,
        secs: 16.0,
    },
    PlantStep {
        station: "mask_writer_t5",
        id: "plant:wafer:mask_writer_t5",
        items_in: &[("mask_blank", 1)],
        fluids_in: &[],
        out: "photomask",
        count: 1,
        secs: 16.0,
    },
    PlantStep {
        station: "wafer_stepper_t5",
        id: "plant:wafer:stepper_t5_l1",
        items_in: &[("wafer_filmed", 4), ("photomask", 1)],
        fluids_in: &[("distilled_water", 400)],
        out: "wafer_l1",
        count: 4,
        secs: 32.0,
    },
    PlantStep {
        station: "layer_etcher_t5",
        id: "plant:wafer:layer_etcher_t5",
        items_in: &[("wafer_l1", 4)],
        fluids_in: &[("distilled_water", 200)],
        out: "wafer_l1_ready",
        count: 4,
        secs: 16.0,
    },
    PlantStep {
        station: "wafer_stepper_t5",
        id: "plant:wafer:stepper_t5_l2",
        items_in: &[("wafer_l1_ready", 4), ("photomask", 1)],
        fluids_in: &[("distilled_water", 400)],
        out: "wafer_g2",
        count: 4,
        secs: 32.0,
    },
    PlantStep {
        station: "wafer_etcher_t5",
        id: "plant:wafer:etcher_t5",
        items_in: &[("wafer_g2", 1)],
        fluids_in: &[("hydrogen", 50)],
        out: "chip_g2",
        count: 8,
        secs: 12.0,
    },
    PlantStep {
        station: "frame_stamper_t5",
        id: "plant:pack:frame_stamper_t5",
        items_in: &[("copper_plate", 1)],
        fluids_in: &[],
        out: "lead_frame",
        count: 8,
        secs: 2.0,
    },
    PlantStep {
        station: "die_bonder_t5",
        id: "plant:pack:die_bonder_t5",
        items_in: &[("chip_g2", 4), ("lead_frame", 4)],
        fluids_in: &[("molten_tin", 20)],
        out: "ic_mounted",
        count: 4,
        secs: 4.0,
    },
    PlantStep {
        station: "wire_bonder_t5",
        id: "plant:pack:wire_bonder_t5",
        items_in: &[("ic_mounted", 4), ("wire", 1)],
        fluids_in: &[],
        out: "ic_wired",
        count: 4,
        secs: 6.0,
    },
    PlantStep {
        station: "mold_press_t5",
        id: "plant:pack:mold_press_t5",
        items_in: &[("ic_wired", 8), ("sand", 1)],
        fluids_in: &[("naphtha", 100)],
        out: "ic_molded",
        count: 8,
        secs: 6.0,
    },
    PlantStep {
        station: "trim_tester_t5",
        id: "plant:pack:trim_tester_t5",
        items_in: &[("ic_molded", 4)],
        fluids_in: &[],
        out: "ic_g2",
        count: 4,
        secs: 2.0,
    },
];

/// 将远外域钨矿与二代芯片厂房工序记入来源表（仅登记当前物品表中存在的条目）。
pub(crate) fn era7_ways(items: &ItemRegistry, ways: &mut BTreeMap<String, Vec<Way>>) {
    let has = |key: &str| items.id(key).is_some();
    if has(VOYAGE_CONSOLE) && has(FAR_ORE_TUNGSTEN) {
        ways.entry(FAR_ORE_TUNGSTEN.to_owned())
            .or_default()
            .push(Way::bare(
                How::Machine(VOYAGE_CONSOLE.to_owned(), "voyage:far:ore_tungsten".into()),
                1,
                FAR_MINE_SECS,
            ));
    }
    for step in CHIP_G2_STEPS {
        if !has(step.station) || !has(step.out) || !step.items_in.iter().all(|(k, _)| has(k)) {
            continue;
        }
        let mut inputs = Vec::with_capacity(step.items_in.len() + step.fluids_in.len());
        inputs.extend(step.items_in.iter().map(|(k, n)| ((*k).to_owned(), *n)));
        inputs.extend(step.fluids_in.iter().map(|(k, n)| ((*k).to_owned(), *n)));
        ways.entry(step.out.to_owned()).or_default().push(Way {
            how: How::Machine(step.station.to_owned(), step.id.to_owned()),
            inputs,
            out: step.count,
            secs: step.secs,
        });
    }
}

#[cfg(test)]
mod tests;
