//! 青铜时代的石灰、灰浆、灰浆建材，以及筛砾取燧石（数量与工时暂定）。
//!
//! 石灰窑烧石灰石出生石灰，熟化池把它化开并拌灰浆，筛分台把砾石分成细沙和燧石；
//! 三样都不耗电、漏斗能喂料接成品。熟化、拌灰和捡燧石也能徒手做，产出低。

use serde_json::{json, Value};

use super::early::{id, made, Made};
use crate::shard_items::PROVISIONAL_PREFIX;

const LIME_KILN: &str = "lime_kiln";
const LIME_PIT: &str = "lime_pit";
const SIEVE: &str = "sieve";

/// 本文件的工位配方。
pub(super) fn station_rows() -> Vec<Made> {
    let mut rows = vec![
        made(
            "slake",
            LIME_PIT,
            &[("quicklime", 2)],
            ("slaked_lime", 2),
            6_000,
        ),
        made(
            "mortar",
            LIME_PIT,
            &[("slaked_lime", 2), ("sand", 4)],
            ("lime_mortar", 6),
            8_000,
        ),
        made(
            "tan_limed",
            "tanning_vat",
            &[("hide", 2), ("slaked_lime", 1)],
            ("tanned_leather", 4),
            12_000,
        ),
        made(
            "glaze",
            super::EARTH_KILN_STATION,
            &[("brick", 4), ("slaked_lime", 1)],
            ("glazed_brick", 4),
            10_000,
        ),
    ];
    for fuel in ["charcoal", "coal"] {
        rows.push(made(
            format!("burn_lime_{fuel}"),
            LIME_KILN,
            &[("limestone", 2), (fuel, 1)],
            ("quicklime", 3),
            10_000,
        ));
    }
    let mut sift = made("sift_gravel", SIEVE, &[("gravel", 4)], ("sand", 3), 4_000);
    sift.side = Some(("flint", 1));
    rows.push(sift);
    rows
}

/// 徒手（合成格）做法：编号后缀、用料、产出。
const BY_HAND: &[(&str, &[&str], &str, u32)] = &[
    ("slake", &["quicklime", "quicklime"], "slaked_lime", 1),
    ("mortar", &["slaked_lime", "sand", "sand"], "lime_mortar", 2),
    ("pick_flint", &["gravel", "gravel", "gravel"], "flint", 1),
];

/// 工作台做法：编号后缀、摆法、字母对应的料、产出。
type Shape = (
    &'static str,
    &'static [&'static str],
    &'static [(&'static str, &'static str)],
    (&'static str, u32),
);

const SHAPED: &[Shape] = &[(
    "flint_arrow",
    &["F", "S", "B"],
    &[("F", "flint"), ("S", "stick"), ("B", "fiber")],
    ("arrow_flint", 8),
)];

/// 灰浆建材和磨光石材：它们是机器壳表里的方块，配方按壳配方编号。
const WALLS: &[Shape] = &[
    (
        "lime_plaster_wall",
        &["PPP", "PMP", "PPP"],
        &[("P", "plank"), ("M", "lime_mortar")],
        ("lime_plaster_wall", 8),
    ),
    (
        "mortar_brick_wall",
        &["BMB", "MBM", "BMB"],
        &[("B", "brick"), ("M", "lime_mortar")],
        ("mortar_brick_wall", 8),
    ),
    (
        "mortar_cobble_wall",
        &["CMC", "MCM", "CMC"],
        &[("C", "cobble"), ("M", "lime_mortar")],
        ("mortar_cobble_wall", 8),
    ),
    (
        "lime_floor_tile",
        &["SMS", "M M", "SMS"],
        &[("S", "stone"), ("M", "lime_mortar")],
        ("lime_floor_tile", 8),
    ),
    (
        "glazed_brick_wall",
        &["BBB", "BMB", "BBB"],
        &[("B", "glazed_brick"), ("M", "lime_mortar")],
        ("glazed_brick_wall", 8),
    ),
    (
        "polished_stone",
        &["SSS", "S S", "SSS"],
        &[("S", "stone")],
        ("polished_stone", 6),
    ),
    (
        "polished_limestone",
        &["SSS", "S S", "SSS"],
        &[("S", "limestone")],
        ("polished_limestone", 6),
    ),
    (
        "earth_race",
        &["K K", "K K", "KKK"],
        &[("K", "clay")],
        ("earth_race", 8),
    ),
    (
        "lined_race",
        &["S S", "M M", "SSS"],
        &[("S", "stone"), ("M", "lime_mortar")],
        ("lined_race", 8),
    ),
    (
        "reservoir",
        &["S S", "S S", "MMM"],
        &[("S", "stone"), ("M", "lime_mortar")],
        ("reservoir", 4),
    ),
];

fn bench(id: String, &(_, shape, keys, out): &Shape) -> Value {
    let key: serde_json::Map<String, Value> = keys
        .iter()
        .map(|&(letter, item)| (letter.to_owned(), json!(item)))
        .collect();
    json!({"id": id, "station": "workbench", "shape": shape, "key": key,
           "output": {"item": out.0, "count": out.1}})
}

/// 某个灰浆建材的壳配方。
pub(in crate::shard_items) fn wall(key: &str) -> Option<Value> {
    let w = WALLS.iter().find(|w| w.0 == key)?;
    Some(bench(format!("{PROVISIONAL_PREFIX}shell_{key}"), w))
}

/// 徒手和工作台配方。缺料或缺产物的跳过。
pub(super) fn recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let by_hand = BY_HAND
        .iter()
        .filter(|(_, ins, out, _)| ins.iter().all(|k| exists(k)) && exists(out))
        .map(|&(tag, ins, out, n)| {
            json!({"id": id(&format!("hand_{tag}")), "station": "hand",
                   "shapeless": ins, "output": {"item": out, "count": n}})
        });
    let shaped = SHAPED
        .iter()
        .filter(|(_, _, keys, out)| keys.iter().all(|(_, k)| exists(k)) && exists(out.0))
        .map(|w| bench(id(w.0), w));
    by_hand.chain(shaped).collect()
}
