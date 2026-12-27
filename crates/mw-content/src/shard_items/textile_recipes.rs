//! 纺织染整与工业用布（暂定，待平衡）。
//!
//! 纤维在浸制槽里沤过才能纺细纱，短纤落下做纸浆；细纱织帆布，布上浆整理成滤布，
//! 细纱浸成绝缘带，帆布夹线压成传动带。工业用布接进现有用途时是另一条更省的做法，原配方保留。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// 本线新增的物品：键、中文名、颜色。
const ITEMS: [(&str, &str, u32); 10] = [
    ("twill_cloth", "斜纹布", 0x5A_6E_8C),
    ("carded_sliver", "梳理条", 0xD8_CC_A8),
    ("ply_yarn", "并捻线", 0xE6_DD_C4),
    ("bleached_cloth", "漂白布", 0xF8_F8_F4),
    ("retted_fiber", "沤制纤维", 0xB0_96_66),
    ("fine_yarn", "细纱", 0xF2_EF_DE),
    ("canvas", "帆布", 0xC8_B0_90),
    ("filter_cloth", "滤布", 0xB9_C8_C2),
    ("insulating_tape", "绝缘带", 0x43_43_43),
    ("drive_belt", "传动带", 0x6B_44_2E),
];

/// 物品行，接在分片物品之后。
pub(super) fn item_rows() -> Vec<Value> {
    ITEMS
        .iter()
        .map(|&(key, name, color)| {
            json!({"key": key, "name": name, "category": "material",
                   "max_stack": super::DEFAULT_STACK, "color": color})
        })
        .collect()
}

/// 单料机器配方：标签、工位、投入、产出、工时（毫秒）。
type Single = (
    &'static str,
    &'static str,
    (&'static str, u32),
    (&'static str, u32),
    u64,
);

const SINGLE: [Single; 12] = [
    // 废布打碎回浆。
    (
        "rag_cloth",
        "crusher",
        ("cloth", 1),
        ("wood_pulp", 2),
        4_000,
    ),
    (
        "rag_filter",
        "crusher",
        ("filter_cloth", 1),
        ("wood_pulp", 2),
        4_000,
    ),
    // 晾干梳过的纤维条，纺车出纱翻倍。
    (
        "card",
        "drying_rack",
        ("retted_fiber", 2),
        ("carded_sliver", 2),
        6_000,
    ),
    (
        "sliver_spin",
        "spinner",
        ("carded_sliver", 2),
        ("fine_yarn", 2),
        8_000,
    ),
    // 细纱两股并捻，织帆布省一半纱。
    ("ply", "spinner", ("fine_yarn", 2), ("ply_yarn", 2), 4_000),
    ("ply_canvas", "loom", ("ply_yarn", 2), ("canvas", 1), 8_000),
    (
        "tape",
        "tanning_vat",
        ("fine_yarn", 1),
        ("insulating_tape", 2),
        6_000,
    ),
    (
        "ret",
        "tanning_vat",
        ("fiber", 4),
        ("retted_fiber", 4),
        12_000,
    ),
    (
        "fine_spin",
        "spinner",
        ("retted_fiber", 2),
        ("fine_yarn", 1),
        6_000,
    ),
    ("canvas", "loom", ("fine_yarn", 4), ("canvas", 1), 8_000),
    (
        "size_cloth",
        "tanning_vat",
        ("cloth", 1),
        ("filter_cloth", 1),
        8_000,
    ),
    // 电池隔膜：一块滤布顶原来两块布出的三倍。
    (
        "separator_filter",
        "assembler",
        ("filter_cloth", 1),
        ("separator_film", 3),
        4_000,
    ),
];

/// 染色用的植物染料颜色：染料 `dye_X`、色布 `cloth_X`。
const COLOURS: [&str; 8] = [
    "white", "black", "red", "orange", "yellow", "green", "blue", "violet",
];

/// 浸制槽染色：漂过的布吃色匀，一份布一份染料出两块色布。
fn dyeing<'a>(exists: &'a impl Fn(&str) -> bool) -> impl Iterator<Item = Value> + 'a {
    COLOURS.iter().filter_map(move |colour| {
        let dye = format!("dye_{colour}");
        // 紫布块的键沿用 purple。
        let cloth = format!(
            "cloth_{}",
            if *colour == "violet" {
                "purple"
            } else {
                colour
            }
        );
        if !(exists("bleached_cloth") && exists(&dye) && exists(&cloth)) {
            return None;
        }
        let inputs = [("bleached_cloth", 1), (dye.as_str(), 1)];
        let tag = format!("dye_{colour}");
        machine(&tag, "tanning_vat", (&cloth, 2), &inputs, 8_000)
    })
}

/// 装配机多料配方：标签、产出、投入。
type Assembled = (&'static str, (&'static str, u32), [(&'static str, u32); 2]);

const ASSEMBLED: [Assembled; 4] = [
    // 斜纹：粗纬细经交织，耐磨。
    ("twill", ("twill_cloth", 2), [("yarn", 2), ("fine_yarn", 2)]),
    // 斜纹布打铺盖，不用毛毡。
    (
        "twill_bedroll",
        ("field_bedroll", 1),
        [("twill_cloth", 4), ("rope", 2)],
    ),
    ("belt", ("drive_belt", 2), [("canvas", 2), ("yarn", 2)]),
    // 绝缘带缠线：同样的线出两倍电缆，不用黄铜板。
    (
        "cable_tape",
        ("cable", 4),
        [("wire", 3), ("insulating_tape", 1)],
    ),
];
const ASSEMBLE_MS: u64 = 4_000;

/// 工作台配方：产出、件数、摆法、字母表。
type Shaped = (
    &'static str,
    u32,
    [&'static str; 2],
    &'static [(&'static str, &'static str)],
);

const SHAPED: [Shaped; 2] = [
    // 漂白布轻而密，做滑翔翼省一半布。
    (
        "glider",
        1,
        ["BB", "SS"],
        &[("B", "bleached_cloth"), ("S", "stick")],
    ),
    // 传动带替下一半木板，件数翻倍。
    (
        "conveyor",
        12,
        ["DDD", "BSB"],
        &[
            ("D", "drive_belt"),
            ("B", "plate_brass"),
            ("S", "drive_shaft"),
        ],
    ),
];

/// 沤麻落下的短纤：`(配方编号, 物品键, 数量)`。
pub fn textile_byproducts(exists: &impl Fn(&str) -> bool) -> Vec<(String, String, u32)> {
    let ready = ["fiber", "retted_fiber", "wood_pulp"]
        .iter()
        .all(|k| exists(k));
    ready
        .then(|| (id("ret"), "wood_pulp".to_owned(), 1))
        .into_iter()
        .collect()
}

fn id(tag: &str) -> String {
    format!("{PROVISIONAL_PREFIX}textile_{tag}")
}

fn machine(
    tag: &str,
    station: &str,
    out: (&str, u32),
    inputs: &[(&str, u32)],
    ms: u64,
) -> Option<Value> {
    // 装配机不在暂定平衡表里，能耗照电缆配方每秒 20 计。
    let energy = if station == "assembler" {
        ms / 50
    } else {
        energy_for(station_balance(station)?, ms)
    };
    let inputs: Vec<Value> = inputs
        .iter()
        .map(|(item, count)| json!({"item": item, "count": count}))
        .collect();
    Some(json!({"id": id(tag), "station": station,
        "output": {"item": out.0, "count": out.1}, "inputs": inputs,
        "time_ms": ms, "energy": energy}))
}

/// 纺织染整的全部配方。`exists` 判断物品键是否已登记，缺料的配方跳过。
pub fn textile_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let single = SINGLE
        .iter()
        .filter(|r| exists(r.2 .0) && exists(r.3 .0))
        .filter_map(|r| machine(r.0, r.1, r.3, &[r.2], r.4));
    let assembled = ASSEMBLED
        .iter()
        .filter(|r| exists(r.1 .0) && r.2.iter().all(|i| exists(i.0)))
        .filter_map(|r| machine(r.0, "assembler", r.1, &r.2, ASSEMBLE_MS));
    let shaped = SHAPED
        .iter()
        .filter(|r| exists(r.0) && r.3.iter().all(|k| exists(k.1)))
        .map(|r| {
            let key: serde_json::Map<String, Value> =
                r.3.iter()
                    .map(|(c, k)| ((*c).to_owned(), json!(k)))
                    .collect();
            json!({"id": id(r.0), "station": "workbench", "shape": r.2, "key": key,
                "output": {"item": r.0, "count": r.1}})
        });
    // 草木灰漂白排在上浆之前：浸制槽里有灰就漂，只有布就上浆。
    let bleach = ["cloth", "ash_plant", "bleached_cloth"]
        .iter()
        .all(|k| exists(k))
        .then(|| {
            let inputs = [("cloth", 4), ("ash_plant", 2)];
            machine(
                "ash_bleach",
                "tanning_vat",
                ("bleached_cloth", 4),
                &inputs,
                30_000,
            )
        })
        .flatten();
    bleach
        .into_iter()
        .chain(single)
        .chain(assembled)
        .chain(shaped)
        .chain(dyeing(exists))
        .collect()
}
