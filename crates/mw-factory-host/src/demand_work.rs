//! 不走配方表的做法（整厂工序、发射任务、终局机构）的账目，供排产推算读取。
//! 只读现有数值，不参与模拟。名字都不带 `base:`。

use mw_endgame::archive::{star_marks, PARTICLE_MS};
use mw_endgame::resolver::BASE_BATCH_MS;
use mw_mod_endgame_site::{sample_yields_for_level, CATALYST_SMELTS};

/// 一种做法一批的账。
pub struct Work {
    /// 做这道工序的方块。
    pub block: &'static str,
    /// 厂房终端或配套主机；没有就是空串。
    pub terminal: &'static str,
    /// 投料与件数。
    pub inputs: Vec<(&'static str, u32)>,
    /// 进料流体与毫升。
    pub fluids_in: Vec<(&'static str, u32)>,
    /// 产物与件数，首项是主产物。
    pub outputs: Vec<(&'static str, u32)>,
    /// 出料流体与毫升。
    pub fluids_out: Vec<(&'static str, u32)>,
    /// 一批耗时，游戏毫秒。
    pub ms: u64,
    /// 运行时每秒耗电。
    pub power: u64,
}

// 催化熔炉一批的时长、催化液与残液量，和 mw-endgame 催化单元的默认值一致。
const SMELT_MS: u64 = 20_000;
const SMELT_ML: u32 = 1_000;
const RESIDUE_ML: u32 = 900;
const SMELT_POWER: u64 = 1_000;

fn special(block: &'static str, ms: u64, power: u64) -> Work {
    Work {
        block,
        terminal: "",
        inputs: Vec::new(),
        fluids_in: Vec::new(),
        outputs: Vec::new(),
        fluids_out: Vec::new(),
        ms,
        power,
    }
}

/// 一台微粒收集器：按固定周期出一份。
fn collector() -> Work {
    Work {
        outputs: vec![("stellar_particle", 1)],
        ..special("particle_collector", PARTICLE_MS, 20)
    }
}

// 聚变环与等离子涡轮：和 mw-mod-powerplant 的 FUSION_RECIPE 一致；涡轮按 1:1 回收冷却等离子。
fn plasma() -> [Work; 2] {
    [
        Work {
            fluids_in: vec![("fusion_feed_a", 10), ("fusion_feed_b", 10)],
            fluids_out: vec![("hot_plasma", 10)],
            ..special("fusion_ring_controller_t5", 2_000, 0)
        },
        Work {
            fluids_in: vec![("hot_plasma", 100)],
            fluids_out: vec![("cooled_plasma", 100)],
            ..special("plasma_turbine_controller_t5", 1_000, 0)
        },
    ]
}

/// 三级解析炉解析一份一级样本。
fn resolver() -> Work {
    let mut outputs = vec![("star_mark_crystal", star_marks(0, 1) as u32)];
    outputs.extend(sample_yields_for_level(3));
    Work {
        inputs: vec![("region_sample_t1", 1)],
        outputs,
        ..special("resolver_controller_t3", u64::from(BASE_BATCH_MS), 0)
    }
}

fn smelts() -> impl Iterator<Item = Work> {
    CATALYST_SMELTS.iter().map(|s| Work {
        inputs: s.inputs.to_vec(),
        fluids_in: vec![(s.fluids[0], SMELT_ML)],
        outputs: vec![s.output],
        fluids_out: vec![(s.fluids[1], RESIDUE_ML)],
        ..special("catalyst_forge_controller", SMELT_MS, SMELT_POWER)
    })
}

/// 全部不走配方表的做法。
pub fn all_work() -> impl Iterator<Item = Work> {
    let special = [collector(), resolver()];
    crate::plants::plant_work()
        .chain(crate::launch::launch_work())
        .chain(smelts())
        .chain(special)
        .chain(plasma())
}
