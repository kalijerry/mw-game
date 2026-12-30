//! 工艺结构登记规格与伸缩层数到能力的映射。
//!
//! 新接入一座工艺结构只需：新增蓝图文件、新增规则模块定义 [`ProcessSpec`]、
//! 在 [`PROCESS_SPECS`] 末尾加一行登记。

use super::particle_array::PARTICLE_ARRAY_SPEC;
use mw_machine::MachineKind;
use mw_structure::process_sample_blueprint::{PROCESS_SAMPLE_CTRL, PROCESS_SAMPLE_ID};

/// 工艺结构控制器在方块注册阶段创建的默认机器规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessKind {
    /// 默认档位。
    pub tier: u8,
    /// 输入物品总槽容量（件）。
    pub input_cap: u32,
    /// 输出物品总槽容量（件）。
    pub output_cap: u32,
    /// 控制器输入流体槽容量表（毫升），顺序对应蓝图 `FluidIn` 编号。
    pub tanks_in: &'static [u32],
    /// 控制器输出流体槽容量表（毫升），顺序对应蓝图 `FluidOut` 编号。
    pub tanks_out: &'static [u32],
}

impl ProcessKind {
    /// 转换为底层机器注册表使用的 [`MachineKind`]。
    pub fn machine_kind(self) -> MachineKind {
        MachineKind {
            tier: self.tier,
            slots: 1,
            width: 1,
            input_cap: self.input_cap,
            output_cap: self.output_cap,
            tanks_in: self.tanks_in.to_vec(),
            tanks_out: self.tanks_out.to_vec(),
        }
    }
}

/// 伸缩层数映射出的实时加工能力。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessCap {
    /// 同时在制的工位数。
    pub slots: usize,
    /// 每批并入的配方份数。
    pub bulk: u32,
    /// 提速百分比（0 表示原速）。
    pub haste_pct: u32,
    /// 可选的档位覆盖（`None` 保留控制器默认档位）。
    pub tier: Option<u8>,
}

/// 一座工艺结构接入通用宿主所需的全部静态配置。
#[derive(Clone, Copy)]
pub struct ProcessSpec {
    /// 对应的结构蓝图编号（与 `mw_structure` 蓝图 `id` 一致）。
    pub blueprint_id: &'static str,
    /// 控制器方块稳定名（带 `base:`）。
    pub controller_block: &'static str,
    /// 复用的现有工场工位方块名（带 `base:`）。
    pub station_block: &'static str,
    /// 控制器默认机器规格。
    pub default_kind: ProcessKind,
    /// 可选的耗材物品稳定键（不带 `base:`）。
    pub supply_item: Option<&'static str>,
    /// 每新开一批次消耗的耗材件数（0 表示仅验证耗材口存在、不强制扣料）。
    pub supply_per_batch: u32,
    /// 伸缩层数到加工能力的纯函数。
    pub cap: fn(u32) -> ProcessCap,
}

/// 最小样例结构的伸缩能力映射：3 至 7 层对应 1 至 5 个并行工位及 0% 至 40% 提速。
pub fn sample_cap(segments: u32) -> ProcessCap {
    let clamped = segments.clamp(3, 7);
    ProcessCap {
        slots: (clamped - 2) as usize,
        bulk: 1,
        haste_pct: (clamped - 3) * 10,
        tier: None,
    }
}

/// 工艺结构宿主契约的最小样例登记（复用现有 `base:press` 配方，供测试与验收）。
pub const SAMPLE_SPEC: ProcessSpec = ProcessSpec {
    blueprint_id: PROCESS_SAMPLE_ID,
    controller_block: PROCESS_SAMPLE_CTRL,
    station_block: "base:press",
    default_kind: ProcessKind {
        tier: 1,
        input_cap: 64,
        output_cap: 64,
        tanks_in: &[4000, 4000],
        tanks_out: &[4000],
    },
    supply_item: Some("coal"),
    supply_per_batch: 0,
    cap: sample_cap,
};

/// 宿主自动安装的工艺结构清单；新结构在此追加一行。
pub const PROCESS_SPECS: &[ProcessSpec] = &[
    SAMPLE_SPEC,
    super::deposit_extractor::SPEC,
    super::forming::spec(0),
    super::forming::spec(1),
    super::forming::spec(2),
    super::forming::spec(3),
    super::forming::spec(4),
    PARTICLE_ARRAY_SPEC,
    super::fractionation_tower::TOWER_2,
    super::fractionation_tower::TOWER_3,
    super::fractionation_tower::TOWER_4,
    super::fractionation_tower::TOWER_5,
    super::compartment_tank::SPEC,
    super::assembly_specs::spec(0),
    super::assembly_specs::spec(1),
    super::assembly_specs::spec(2),
    super::assembly_specs::spec(3),
    super::assembly_specs::spec(4),
    super::reactor_specs::spec(0),
    super::reactor_specs::spec(1),
    super::reactor_specs::spec(2),
    super::reactor_specs::spec(3),
    super::reactor_specs::spec(4),
];
