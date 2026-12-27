//! 不走配方表的做法（整厂工序、发射任务、终局机构）的账目，供排产推算读取。
//! 只读现有数值，不参与模拟。名字都不带 `base:`。

use mw_endgame::archive::{star_marks, PARTICLE_MS};
use mw_endgame::dense_works::{Aim, Material, Pace, Press, PressRig, SinterRig, Verdict};
use mw_endgame::dense_works::{MATERIALS, REPRESS_SECS};
use mw_endgame::resolver::BASE_BATCH_MS;
use mw_mod_dense::{DenseIds, FURNACE_POWER, HOT_SLEEVE, PRESS_POWER, SLEEVE};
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

/// 致密核的压制和烧结。按最朴素的摆法算：一座去应力炉、三级慢压；铜线圈，水给足，旁边没有磁敏设备。
fn dense() -> impl Iterator<Item = Work> {
    let rig = PressRig {
        ovens: 1,
        ..PressRig::default()
    };
    let field = SinterRig {
        cold: 1_000,
        ..SinterRig::default()
    };
    let again = match field.verdict() {
        Verdict::Pass => 0,
        _ => REPRESS_SECS,
    };
    let press = move |m: &'static Material, pure: bool| {
        let one = Press::new(0, pure, Pace::Slow, true);
        let plan = one.plan(&rig).filter(|p| p.cracks.is_none())?;
        Some(Work {
            inputs: vec![
                (name(DenseIds::powder(m, pure)), m.powder(pure)),
                (SLEEVE, 1),
            ],
            outputs: vec![(name(DenseIds::blank(m)), 1)],
            ..special("dense_press", u64::from(plan.secs) * 1_000, PRESS_POWER)
        })
    };
    let bake = move |m: &'static Material, aim: Aim| {
        let ms = u64::from(field.secs() + again) * 1_000;
        Work {
            inputs: vec![(name(DenseIds::blank(m)), 1)],
            outputs: vec![(name(DenseIds::core(m, aim)), 1), (HOT_SLEEVE, 1)],
            ..special("constraint_furnace", ms, FURNACE_POWER[0])
        }
    };
    MATERIALS.iter().flat_map(move |m| {
        let aims = Aim::ALL.into_iter().filter(|&a| m.takes(a));
        let blanks = [true, false]
            .into_iter()
            .filter_map(move |pure| press(m, pure));
        blanks.chain(aims.map(move |a| bake(m, a)))
    })
}

/// 拼出来的物品键留到进程结束；推算工具一次只读一遍。
fn name(key: String) -> &'static str {
    key.leak()
}

/// 全部不走配方表的做法。
pub fn all_work() -> impl Iterator<Item = Work> {
    let special = [collector(), resolver()];
    crate::plants::plant_work()
        .chain(crate::launch::launch_work())
        .chain(smelts())
        .chain(special)
        .chain(plasma())
        .chain(dense())
}
