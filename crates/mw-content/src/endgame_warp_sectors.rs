//! 跃迁门环上的十二个扇区件（数值暂定）：三种段型各分甲、混、乙三档，走样件回装配机重配，
//! 以及十五件门上组件的降档件。上环和分档的规则写在 `mw-endgame`。

use crate::endgame_forge_recipes::Inputs;
use crate::shard_items::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};
use serde_json::{json, Value};

/// 一种段型：扇区件键干、名字、颜色、共用件、专用线组件、返工时换的星熔件。
struct Kind {
    key: &'static str,
    name: &'static str,
    color: u32,
    common: Inputs,
    pieces: [(&'static str, &'static str); 5],
    refit: &'static str,
}

/// 组件和它的降档件。
macro_rules! pair {
    ($key:literal) => {
        ($key, concat!($key, "_b"))
    };
}

const KINDS: [Kind; 3] = [
    Kind {
        key: "bearing",
        name: "承力扇区",
        color: 0x98_A8_B8,
        common: &[("casing_t7", 2), ("stellar_bearing", 2)],
        pieces: [
            pair!("warp_truss"),
            pair!("warp_footing"),
            pair!("warp_ring_rail"),
            pair!("warp_window"),
            pair!("warp_hull"),
        ],
        refit: "stellar_bearing",
    },
    Kind {
        key: "power",
        name: "供能扇区",
        color: 0xE6_A2_3C,
        common: &[("drive_t7", 2), ("stellar_core", 1)],
        pieces: [
            pair!("warp_bus"),
            pair!("warp_reserve"),
            pair!("warp_trickle"),
            pair!("warp_fuel_gland"),
            pair!("warp_cold"),
        ],
        refit: "stellar_core",
    },
    Kind {
        key: "control",
        name: "控制扇区",
        color: 0x4E_C9_B0,
        common: &[
            ("orb_reference", 1),
            ("control_board_t7", 2),
            ("stellar_core", 1),
        ],
        pieces: [
            pair!("warp_logic"),
            pair!("warp_field_board"),
            pair!("warp_console"),
            pair!("warp_solver"),
            pair!("warp_grating"),
        ],
        refit: "stellar_core",
    },
];

/// 各档的后缀、名字、和从第几件组件起换降档件。
const GRADES: [(&str, &str, usize); 3] = [("a", "甲", 5), ("m", "混", 3), ("b", "乙", 0)];

fn item(key: String, name: String, color: u32, max_stack: u32) -> Value {
    json!({"key": key, "name": name, "category": "material", "max_stack": max_stack, "color": color})
}

/// 扇区件、走样件和降档件的物品行。
pub(crate) fn item_rows() -> Vec<Value> {
    let mut out = Vec::new();
    for k in &KINDS {
        for (suffix, grade, _) in GRADES {
            let key = format!("warp_sector_{}_{suffix}", k.key);
            out.push(item(key, format!("{}（{grade}档）", k.name), k.color, 16));
        }
        let key = format!("warp_sector_{}_pre", k.key);
        out.push(item(key, format!("{}（整段预装）", k.name), k.color, 16));
        let key = format!("warp_sector_{}_rework", k.key);
        out.push(item(key, format!("走样的{}", k.name), 0x80_70_68, 16));
    }
    let graded = KINDS.iter().flat_map(|k| k.pieces);
    for (piece, down) in graded {
        let found = crate::GATE_PIECES.iter().find(|p| p.0 == piece);
        // 名单对不上会少一行，配方装配时报缺料。
        if let Some(&(_, name, color)) = found {
            out.push(item(down.into(), format!("{name}（降档）"), color, 16));
        }
    }
    out
}

fn row(id: String, made: String, inputs: &[(String, u64)]) -> Value {
    let ms = assembled_cost(5).time_ms;
    let inputs: Vec<Value> = inputs
        .iter()
        .map(|(item, n)| json!({"item": item, "count": n}))
        .collect();
    json!({
        "id": id,
        "station": "assembler",
        "output": {"item": made, "count": 1},
        "inputs": inputs,
        "time_ms": ms,
        "energy": energy_for_time(ms),
    })
}

/// 九种扇区件的预拼配方和三种返工配方。
pub(crate) fn recipes() -> Vec<Value> {
    let mut out = Vec::new();
    for k in &KINDS {
        let common = || k.common.iter().map(|&(i, n)| (i.to_owned(), n));
        for (suffix, _, high) in GRADES {
            let made = format!("warp_sector_{}_{suffix}", k.key);
            let pieces = k.pieces.iter().enumerate().map(|(i, &(good, down))| {
                let piece = if i < high { good } else { down };
                (piece.to_owned(), 1)
            });
            let inputs: Vec<_> = common().chain(pieces).collect();
            let id = format!("{PROVISIONAL_PREFIX}gate_{made}");
            out.push(row(id, made, &inputs));
        }
        // 返工只能救回混档。
        let rework = format!("warp_sector_{}_rework", k.key);
        let id = format!("{PROVISIONAL_PREFIX}gate_{rework}");
        let inputs = [
            (rework, 1),
            (k.refit.to_owned(), 1),
            ("casing_t5".to_owned(), 1),
        ];
        out.push(row(id, format!("warp_sector_{}_m", k.key), &inputs));
    }
    out
}
