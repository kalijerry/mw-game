//! 组件与首件菌种的暂定配方（待平衡），设计见 `docs/design/industry-core/single-block-controllers.md`。
//!
//! 组件（机壳、控制板、驱动件、执行件）按档位取一种金属：装配机一次做一件，组件线一批四件，
//! 材料比手工装配少 10%，向上取整（`mw_machine::industry_misc_later::ComponentLine::batch_cost`）。

use serde_json::{json, Value};

use super::balance::{PROVISIONAL_PREFIX, STEP_MS};

/// 第 1 至 7 档组件用的金属：板、齿轮、杆的键。
pub(super) const METALS: [[&str; 3]; 7] = [
    ["plate_bronze", "gear_bronze", "rod_bronze"],
    ["iron_plate", "gear_iron", "rod_iron"],
    ["plate_brass", "gear_brass", "rod_brass"],
    ["plate_aluminum", "gear_aluminum", "rod_aluminum"],
    ["plate_titanium", "gear_titanium", "rod_titanium"],
    ["plate_tungsten", "gear_tungsten", "rod_tungsten"],
    ["plate_platinum", "gear_platinum", "rod_platinum"],
];
/// 组件线控制器的最低档与最高档。
pub const LINE_TIERS: std::ops::RangeInclusive<u8> = 3..=7;
/// 改走新工艺的组件：不再用下面的通用装配机和组件线配方。六档控制板见 [`ASSEMBLED_T6`]，其余配方在化工表里（二、三档铸造机浇铸，四档电解机镀铝，五档铸造控制器在氮气里覆钛，六档掺钨粉烧结，七档套上钨铂外壳、用铂液浸渗星际微粒；控制板二档浸锡、三档电解蚀刻、四档铝基板浇铸、五档沉镍、七档换陶瓷基板、铂线键合；驱动件二档铸铜转子、三档水淬、四档铸铝端盖、五档电解抛光、七档换精磨转子再渗铂；执行件二档浇锡衬套、三档电解硬化），都带下一档作底坯。
const RECAST: [&str; 20] = [
    "casing_t2",
    "casing_t3",
    "casing_t4",
    "casing_t5",
    "casing_t6",
    "casing_t7",
    "control_board_t2",
    "control_board_t3",
    "control_board_t4",
    "control_board_t5",
    "control_board_t6",
    "control_board_t7",
    "drive_t2",
    "drive_t3",
    "drive_t4",
    "drive_t5",
    "drive_t6",
    "drive_t7",
    "actuator_t2",
    "actuator_t3",
];
/// 执行件从这一档起只在组件线上总装：一批四件，拿低一档的四件当底坯。
const LINE_ONLY_ACTUATOR: u8 = 4;
/// 六档控制板只有这一条总装路：五样料在六档组件线上一起下，一批四件。
/// 六档机壳、驱动件和执行件改在恒温条件下选配总装，见 `data/topics/refractory.json`。
const ASSEMBLED_T6: [(&str, [(&str, u64); 5]); 1] = [(
    "control_board_t6",
    [
        ("control_board_t5", 4),
        ("circuit", 8),
        ("plate_tungsten", 4),
        ("wire_tungsten", 16),
        ("tube_tungsten", 4),
    ],
)];
/// 总装一批的工时（毫秒），是普通组件批的两倍。
const ASSEMBLY_MS: u64 = 2 * BATCH_MS;
/// 装配一件与一批四件的工时（毫秒）。
pub const PIECE_MS: u64 = 4000;
/// 组件线一批的工时（毫秒）。
pub const BATCH_MS: u64 = 12_000;

/// 组件线控制器的工位名，与方块名相同。
pub fn line_station(tier: u8) -> String {
    format!("component_line_controller_t{tier}")
}

/// 第 `tier` 档组件手工装配一件的材料。每条都要两种物料：单一物料的配方会抢走
/// 接力线上只送一种料的装配机（默认取第一条开得了工的配方）。
fn parts(tier: u8) -> [(&'static str, Vec<(&'static str, u64)>); 4] {
    let [plate, gear, rod] = METALS[usize::from(tier) - 1];
    [
        ("casing", vec![(plate, 4), (rod, 2)]),
        ("control_board", vec![(plate, 1), ("wire", 4)]),
        ("drive", vec![(gear, 3), (rod, 2)]),
        ("actuator", vec![(rod, 4), (gear, 1)]),
    ]
}

fn row(id: String, station: &str, out: &str, n: u32, inputs: &[(&str, u64)], ms: u64) -> Value {
    let inputs: Vec<Value> = inputs
        .iter()
        .map(|(k, n)| json!({"item": k, "count": n}))
        .collect();
    json!({"id": id, "station": station, "output": {"item": out, "count": n},
           "inputs": inputs, "time_ms": ms, "energy": ms / STEP_MS})
}

/// 组件配方：每个组件一条装配机配方、一条组件线配方（一、二、三档并在三档控制器上）。
pub fn component_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let mut out = Vec::new();
    for tier in 1..=7u8 {
        let station = line_station(tier.max(*LINE_TIERS.start()));
        // 六档执行件走恒温总装；七档要渗氮柔轮，见 `actuator_t7_line`。
        if (LINE_ONLY_ACTUATOR..6).contains(&tier) {
            out.extend(line_actuator(exists, tier, &station));
        }
        for (name, need) in parts(tier) {
            let piece = format!("{name}_t{tier}");
            if RECAST.contains(&piece.as_str())
                || (name == "actuator" && tier >= LINE_ONLY_ACTUATOR)
                || !exists(&piece)
                || !need.iter().all(|(k, _)| exists(k))
            {
                continue;
            }
            let id = format!("{PROVISIONAL_PREFIX}part_{piece}");
            out.push(row(id, "assembler", &piece, 1, &need, PIECE_MS));
            let batch: Vec<_> = need
                .iter()
                .map(|(k, n)| (*k, (n * 4 * 9).div_ceil(10)))
                .collect();
            let id = format!("{PROVISIONAL_PREFIX}line_{piece}");
            out.push(row(id, &station, &piece, 4, &batch, BATCH_MS));
        }
    }
    for (piece, need) in ASSEMBLED_T6 {
        if exists(piece) && need.iter().all(|(k, _)| exists(k)) {
            let id = format!("{PROVISIONAL_PREFIX}line_{piece}");
            out.push(row(id, &line_station(6), piece, 4, &need, ASSEMBLY_MS));
            out.extend(prime_line(exists, piece, &need));
        }
    }
    out
}

/// 优级驱动件代替普通五档驱动件做六档驱动件，一批省四分之一的电。
fn prime_line(exists: &impl Fn(&str) -> bool, piece: &str, need: &[(&str, u64)]) -> Option<Value> {
    if piece != "drive_t6" || !exists("drive_t5_prime") {
        return None;
    }
    let need: Vec<_> = (need.iter())
        .map(|&(k, n)| (if k == "drive_t5" { "drive_t5_prime" } else { k }, n))
        .collect();
    let id = format!("{PROVISIONAL_PREFIX}line_{piece}_prime");
    let mut recipe = row(id, &line_station(6), piece, 4, &need, ASSEMBLY_MS);
    recipe["energy"] = json!(ASSEMBLY_MS / STEP_MS * 3 / 4);
    Some(recipe)
}

/// 高档执行件的总装：四件低一档执行件换上本档的杆和齿轮。
fn line_actuator(exists: &impl Fn(&str) -> bool, tier: u8, station: &str) -> Option<Value> {
    let [_, gear, rod] = METALS[usize::from(tier) - 1];
    let (piece, base) = (
        format!("actuator_t{tier}"),
        format!("actuator_t{}", tier - 1),
    );
    let need = [(base.as_str(), 4), (rod, 8), (gear, 4)];
    let ready = exists(&piece) && need.iter().all(|(k, _)| exists(k));
    let id = format!("{PROVISIONAL_PREFIX}line_{piece}");
    ready.then(|| row(id, station, &piece, 4, &need, BATCH_MS))
}

/// 七档执行件的总装：关节靠渗氮柔轮减速，齿轮换下。
/// 柔轮由终局内容登记，分片装配时还没有它，所以这条由终局配方来接。
pub fn actuator_t7_line() -> Value {
    let [_, _, rod] = METALS[6];
    let need = [
        ("actuator_t6", 4),
        (rod, 4),
        ("flexspline", 4),
        ("lubricating_grease", 1),
    ];
    let id = format!("{PROVISIONAL_PREFIX}line_actuator_t7");
    row(id, &line_station(7), "actuator_t7", 4, &need, BATCH_MS)
}

/// 首件菌种样本的手工配方。营养液与培养翻倍是流体配方，在化工表里。
pub fn culture_supply_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    if !(exists("culture_sample") && exists("bone_meal")) {
        return Vec::new();
    }
    let id = format!("{PROVISIONAL_PREFIX}culture_sample");
    vec![row(
        id,
        "assembler",
        "culture_sample",
        1,
        &[("bone_meal", 8)],
        PIECE_MS,
    )]
}
