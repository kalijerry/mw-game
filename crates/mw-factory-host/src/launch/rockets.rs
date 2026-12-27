//! 发射场认得的火箭：飞一趟耗多少、多久回来、分几批带回什么。数值全部暂定。
//!
//! 存档只记序号，画面也按序号挑造型，所以只往表尾加。

use mw_items::ItemRegistry;
use mw_mod_launch::Model;

/// 一种火箭。
pub(super) struct Row {
    rocket: &'static str,
    /// 推进剂罐数。
    cans: u64,
    mission_ms: u64,
    /// 返回舱分几批落地、批次间隔。
    batches: u8,
    gap_ms: u64,
    /// 每一批带回的东西。
    gains: &'static [(&'static str, u64)],
    /// 落回发射台的助推级。
    booster: Option<&'static str>,
}

/// 一次返回的火箭。
pub(super) const fn collector(
    rocket: &'static str,
    cans: u64,
    mission_ms: u64,
    gains: &'static [(&'static str, u64)],
    booster: Option<&'static str>,
) -> Row {
    Row {
        rocket,
        cans,
        mission_ms,
        batches: 1,
        gap_ms: 0,
        gains,
        booster,
    }
}

/// 采矿火箭：两艘往返梭各带一批矿和两架无人机回来。
macro_rules! miner {
    ($rocket:literal, $chunk:literal, $n:literal) => {
        Row {
            rocket: $rocket,
            cans: 32,
            mission_ms: 600_000,
            batches: 2,
            gap_ms: 120_000,
            gains: &[
                ($chunk, $n),
                ("vehicle_drone_used", 2),
                ("station_shuttle", 1),
            ],
            booster: None,
        }
    };
}

/// 全部火箭。
const ROCKETS: &[Row] = &[
    collector(
        "rocket_sounding",
        6,
        120_000,
        &[("stellar_particle", 8)],
        None,
    ),
    collector(
        "rocket_carrier",
        32,
        600_000,
        &[("stellar_particle", 64)],
        None,
    ),
    collector(
        "rocket_reusable",
        40,
        600_000,
        &[("stellar_particle", 96)],
        Some("rocket_booster_used"),
    ),
    // 勘测：带回四类矿团的坐标图，越远的矿团图越少。
    collector(
        "rocket_survey",
        6,
        180_000,
        &[
            ("clump_chart_a", 4),
            ("clump_chart_b", 3),
            ("clump_chart_c", 2),
            ("clump_chart_d", 2),
        ],
        None,
    ),
    miner!("rocket_miner_a", "ore_chunk_clump_a", 32),
    miner!("rocket_miner_b", "ore_chunk_clump_b", 32),
    miner!("rocket_miner_c", "ore_chunk_clump_c", 32),
    miner!("rocket_miner_d", "ore_chunk_clump_d", 32),
    miner!("rocket_miner_a_heavy", "ore_chunk_clump_a", 48),
    miner!("rocket_miner_b_heavy", "ore_chunk_clump_b", 48),
    miner!("rocket_miner_c_heavy", "ore_chunk_clump_c", 48),
    miner!("rocket_miner_d_heavy", "ore_chunk_clump_d", 48),
];

// 物品表里没有的火箭换成谁也不会送来的编号，序号因此不会错位。
const NOBODY: u32 = u32::MAX;

fn rows() -> impl Iterator<Item = (Option<mw_mod_launch::Cargo>, &'static Row)> {
    ROCKETS.iter().map(|r| (None, r)).chain(
        super::station::MISSIONS
            .iter()
            .map(|(cargo, row)| (Some(*cargo), row)),
    )
}

/// 每种发射任务的账：火箭加推进剂换返回件。
pub(crate) fn launch_work() -> impl Iterator<Item = crate::Work> {
    rows().map(|(_, r)| {
        let booster = r.booster.map(|k| (k, 1));
        let gains = (0..r.batches).flat_map(|_| r.gains.iter().map(|&(k, n)| (k, n as u32)));
        crate::Work {
            block: "launch_desk_t6",
            terminal: "launch_pad_t6",
            inputs: vec![(r.rocket, 1), ("propellant_can", r.cans as u32)],
            fluids_in: Vec::new(),
            outputs: gains.chain(booster).collect(),
            fluids_out: Vec::new(),
            ms: r.mission_ms,
            power: 0,
        }
    })
}

pub(super) fn models(items: &ItemRegistry) -> Vec<Model> {
    let id = |key: &str| items.id(key).map(|i| i.0);
    rows()
        .map(|(cargo, row)| Model {
            cargo,
            rocket: id(row.rocket).unwrap_or(NOBODY),
            cans: row.cans,
            mission_ms: row.mission_ms,
            batches: row.batches,
            batch_gap_ms: row.gap_ms,
            gains: row
                .gains
                .iter()
                .filter_map(|&(key, n)| Some((id(key)?, n)))
                .collect(),
            booster: row.booster.and_then(id),
        })
        .collect()
}

/// 型号序号对应的火箭物品键。
pub(super) fn key(kind: u8) -> Option<&'static str> {
    rows().nth(usize::from(kind)).map(|(_, r)| r.rocket)
}
