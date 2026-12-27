//! 石器时代的闷炭、鞣皮、骨角件和搓绳，含骨片捕兽夹（数量与工时暂定）。
//!
//! 鞣皮和劈骨先能徒手做，产出低；鞣皮缸、骨作台不耗电、产出高，漏斗能喂料接成品。
//! 土窑闷炭有两种烧法：敞烧快、出炭少、留下草木灰（鞣皮要用）；盖土闷烧慢、出炭多。

use serde_json::{json, Value};

use super::super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// 鞣皮缸工位名。
const TANNING_VAT: &str = "tanning_vat";
/// 骨作台工位名。
const BONE_BENCH: &str = "bone_bench";
/// 能闷炭的原木。
const LOGS: [&str; 5] = ["log", "log_birch", "log_pine", "log_redwood", "log_steam"];

/// 一条工位配方：编号后缀、工位、投料、产出、工时（毫秒）、第二产出。
pub(super) struct Made {
    tag: String,
    station: &'static str,
    inputs: Vec<(&'static str, u32)>,
    output: (&'static str, u32),
    ms: u64,
    pub(super) side: Option<(&'static str, u32)>,
}

pub(super) fn made(
    tag: impl Into<String>,
    station: &'static str,
    inputs: &[(&'static str, u32)],
    output: (&'static str, u32),
    ms: u64,
) -> Made {
    Made {
        tag: tag.into(),
        station,
        inputs: inputs.to_vec(),
        output,
        ms,
        side: None,
    }
}

fn station_rows() -> Vec<Made> {
    let mut rows = vec![
        made(
            "tan_leather",
            TANNING_VAT,
            &[("hide", 2), ("ash_plant", 1)],
            ("tanned_leather", 3),
            12_000,
        ),
        made(
            "split_bone",
            BONE_BENCH,
            &[("bone", 1)],
            ("bone_shard", 3),
            4_000,
        ),
        made(
            "split_antler",
            BONE_BENCH,
            &[("antler", 1)],
            ("bone_shard", 4),
            4_000,
        ),
        made("loom_rope", "loom", &[("fiber", 3)], ("rope", 4), 4_000),
    ];
    for log in LOGS {
        // 机器按表序取第一条料够的：放了泥土走闷烧，只放原木走敞烧。
        rows.push(made(
            format!("char_sealed_{log}"),
            super::EARTH_KILN_STATION,
            &[(log, 4), ("dirt", 1)],
            ("charcoal", 5),
            20_000,
        ));
        let mut open = made(
            format!("char_open_{log}"),
            super::EARTH_KILN_STATION,
            &[(log, 4)],
            ("charcoal", 3),
            8_000,
        );
        open.side = Some(("ash_plant", 1));
        rows.push(open);
    }
    rows.extend(super::lime::station_rows());
    rows.extend(super::bronze::station_rows());
    rows.extend(super::water_mill::station_rows());
    rows
}

/// 徒手（合成格）做法：编号后缀、用料、产出。
const BY_HAND: &[(&str, [&str; 2], &str, u32)] = &[
    ("tan_leather", ["hide", "ash_plant"], "tanned_leather", 1),
    ("split_bone", ["bone", "cobble"], "bone_shard", 1),
];

pub(super) fn id(tag: &str) -> String {
    format!("{PROVISIONAL_PREFIX}early_{tag}")
}

fn usable(exists: &impl Fn(&str) -> bool) -> impl Iterator<Item = Made> + '_ {
    station_rows().into_iter().filter(move |r| {
        r.inputs.iter().all(|(k, _)| exists(k))
            && exists(r.output.0)
            && r.side.is_none_or(|(k, _)| exists(k))
    })
}

/// 工位配方和徒手配方。缺料或缺产物的跳过。
pub(super) fn recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let by_station = usable(exists).filter_map(|r| {
        let b = station_balance(r.station)?;
        let inputs: Vec<Value> = r
            .inputs
            .iter()
            .map(|&(item, count)| json!({"item": item, "count": count}))
            .collect();
        Some(json!({
            "id": id(&r.tag),
            "station": r.station,
            "output": {"item": r.output.0, "count": r.output.1},
            "inputs": inputs,
            "time_ms": r.ms,
            "energy": energy_for(b, r.ms),
        }))
    });
    let by_hand = BY_HAND
        .iter()
        .filter(|(_, ins, out, _)| ins.iter().all(|k| exists(k)) && exists(out))
        .map(|&(tag, ins, out, n)| {
            json!({"id": id(&format!("hand_{tag}")), "station": "hand",
                   "shapeless": ins, "output": {"item": out, "count": n}})
        });
    by_station
        .chain(by_hand)
        .chain(bone_snare(exists))
        .chain(super::lime::recipes(exists))
        .collect()
}

/// 铁器之前的捕兽夹：骨片顶替铁锭。
fn bone_snare(exists: &impl Fn(&str) -> bool) -> Option<Value> {
    let ready = ["rope", "bone_shard", "snare_trap"]
        .iter()
        .all(|k| exists(k));
    ready.then(|| {
        json!({"id": id("bone_snare"), "station": "workbench", "shape": ["R R", " B ", "R R"],
               "key": {"R": "rope", "B": "bone_shard"},
               "output": {"item": "snare_trap", "count": 2}})
    })
}

/// 敞烧的草木灰：`(配方编号, 物品键, 数量)`。
pub(super) fn byproducts(exists: &impl Fn(&str) -> bool) -> Vec<(String, String, u32)> {
    usable(exists)
        .filter_map(|r| r.side.map(|(k, n)| (id(&r.tag), k.to_owned(), n)))
        .collect()
}
