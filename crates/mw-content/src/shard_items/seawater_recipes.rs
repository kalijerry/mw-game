//! 海水与苦卤的机器和工序。浓缩每一级收什么、提锂的取舍按 `mw-saltworks` 算。

mod bittern;

use std::sync::LazyLock;

use mw_saltworks::Liquor;
use serde_json::{json, Value};

/// 机器和流体配方，写法同 `data/timber_chem.json`。
pub fn json() -> &'static str {
    static TEXT: LazyLock<String> =
        LazyLock::new(|| json!({ "machines": machines(), "fluid_recipes": recipes() }).to_string());
    &TEXT
}

/// 方块（也是工位名）、档位、进料罐、出料罐、世界条件。
type Row = (
    &'static str,
    u8,
    &'static [u32],
    &'static [u32],
    &'static str,
);

const MACHINES: [Row; 10] = [
    ("sea_intake", 3, &[], &[16_000], "sea"),
    ("sea_outfall", 3, &[8_000], &[], ""),
    ("salt_pan", 2, &[16_000], &[8_000], "daylight"),
    ("crystal_pan", 2, &[8_000], &[4_000], "daylight"),
    ("sea_evaporator", 3, &[16_000, 8_000], &[8_000], ""),
    ("sea_distiller", 3, &[8_000, 4_000], &[4_000, 4_000], ""),
    ("ro_unit", 3, &[16_000], &[8_000, 8_000, 2_000], ""),
    ("brine_reactor", 3, &[4_000, 4_000], &[4_000], ""),
    ("bromine_stripper", 3, &[4_000, 1_000], &[4_000, 2_000], ""),
    ("lithium_column", 3, &[4_000], &[4_000, 2_000], ""),
];

fn machines() -> Vec<Value> {
    MACHINES
        .iter()
        .map(|&(key, tier, tanks_in, tanks_out, world)| {
            let mut m = json!({
                "block": format!("base:{key}"), "station": key, "tier": tier,
                "slots": 2, "width": 1, "input_cap": 64, "output_cap": 64,
                "tanks_in": tanks_in, "tanks_out": tanks_out
            });
            if !world.is_empty() {
                m["world_input"] = json!(world);
            }
            if key == "sea_outfall" {
                m["outfall"] = json!(true);
            }
            m
        })
        .collect()
}

type Goods<'a> = &'a [(&'a str, u32)];

/// 一条工序：耗电按每秒 20 单位算，`powered` 为假的是露天或自流，不耗电。
fn recipe(
    key: &str,
    station: &str,
    (items, inputs): (Goods, Goods),
    (item_outputs, outputs): (Goods, Goods),
    (seconds, powered): (u32, bool),
) -> Value {
    let kept = |goods: Goods| -> Vec<(String, u32)> {
        let some = goods.iter().filter(|(_, n)| *n > 0);
        some.map(|&(k, n)| (k.to_owned(), n)).collect()
    };
    json!({
        "key": key, "station": station,
        "items": kept(items), "inputs": kept(inputs),
        "item_outputs": kept(item_outputs), "outputs": kept(outputs),
        "time_ms": seconds * 1000, "energy": if powered { seconds * 20 } else { 0 }
    })
}

/// 蒸发一级：石膏和食盐件数由浓度决定。
fn evaporate(
    key: &str,
    station: &str,
    (feed, liquor): (&str, Liquor),
    (into, volume): (&str, u32),
    steam: u32,
    time: (u32, bool),
) -> Value {
    let (after, deposit) = liquor.evaporate(volume);
    recipe(
        key,
        station,
        (&[], &[(feed, liquor.volume), ("steam", steam)]),
        (
            &[("gypsum", deposit.gypsum), ("salt", deposit.salt)],
            &[(into, after.volume)],
        ),
        time,
    )
}

fn recipes() -> Vec<Value> {
    let sea = Liquor::sea(8_000);
    let reject = Liquor {
        seawater: 8_000,
        volume: 4_000,
    };
    let strong = Liquor {
        seawater: 16_000,
        volume: 4_000,
    };
    let mut out = vec![
        recipe(
            "draw_sea",
            "sea_intake",
            (&[], &[]),
            (&[], &[("seawater", 8_000)]),
            (4, true),
        ),
        evaporate(
            "pan_sea",
            "salt_pan",
            ("seawater", sea),
            ("brine", 2_000),
            0,
            (20, false),
        ),
        evaporate(
            "pan_reject",
            "salt_pan",
            ("sea_concentrate", reject),
            ("brine", 2_000),
            0,
            (10, false),
        ),
        evaporate(
            "pan_brine",
            "crystal_pan",
            ("brine", strong),
            ("bittern", 400),
            0,
            (30, false),
        ),
        evaporate(
            "steam_sea",
            "sea_evaporator",
            ("seawater", sea),
            ("brine", 2_000),
            2_000,
            (6, true),
        ),
        evaporate(
            "steam_reject",
            "sea_evaporator",
            ("sea_concentrate", reject),
            ("brine", 2_000),
            1_000,
            (4, true),
        ),
        evaporate(
            "steam_brine",
            "sea_evaporator",
            ("brine", strong),
            ("bittern", 400),
            1_000,
            (8, true),
        ),
        recipe(
            "distil_sea",
            "sea_distiller",
            (&[], &[("seawater", 4_000), ("steam", 1_000)]),
            (
                &[],
                &[("distilled_water", 2_000), ("sea_concentrate", 2_000)],
            ),
            (8, true),
        ),
        recipe(
            "osmose_sea",
            "ro_unit",
            (&[("ro_cartridge", 1)], &[("seawater", 8_000)]),
            (
                &[],
                &[
                    ("soft_water", 3_600),
                    ("sea_concentrate", 4_000),
                    ("waste_water", 400),
                ],
            ),
            (8, true),
        ),
    ];
    for (key, feed) in [
        ("outfall_backwash", "waste_water"),
        ("outfall_tail", "tail_brine"),
    ] {
        out.push(recipe(
            key,
            "sea_outfall",
            (&[], &[(feed, 1_000)]),
            (&[], &[]),
            (2, false),
        ));
    }
    out.extend(bittern::recipes());
    out
}
