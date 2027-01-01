//! 多维度介质场与大气密度廓线：为气动、浮力与水动计算提供唯一、确定、可查询的介质来源。
//!
//! 指数衰减与三次平滑真空截断见决策 0013（默认系数待实机校准）：
//! `y <= base_y` 取 `rho_0`；`base_y < y <= taper_start` 取 `rho_0 * exp(-(y - base_y) / H)`；
//! `taper_start < y < cutoff_alt` 乘以 `1 - s²(3 - 2s)`；`y >= cutoff_alt` 取 `0.0`。
//!
//! 所有计算只依赖显式输入，不读取墙钟或使用线程；对非有限与越界输入均做安全钳制。
mod atmosphere;
mod waves;

pub use atmosphere::AtmosphereProfile;
pub use waves::{WaveFrame, WaveSample, Waves};

use crate::gravity::DimensionId;
use crate::types::PhysicsError;
use std::collections::BTreeMap;

/// 主世界海平面暂定空气密度基准 `rho_0`（项目质量单位/格³）。
pub const DEFAULT_SEA_AIR_DENSITY: f64 = 0.026;
/// 标准水密度基准（项目质量单位/格³，1 格水质量 = 1.0）。
pub const DEFAULT_WATER_DENSITY: f64 = 1.0;
/// 主世界海平面参考海拔 `y_0`（格）。
pub const DEFAULT_BASE_Y: f64 = 64.0;
/// 主世界大气标高 `H`（格）。
pub const DEFAULT_SCALE_HEIGHT: f64 = 400.0;
/// 主世界高空平滑衰减起点 `y_fade`（格）。
pub const DEFAULT_TAPER_START: f64 = 1200.0;
/// 主世界真空截断高度 `y_vac`（格）。
pub const DEFAULT_CUTOFF_ALT: f64 = 1600.0;
/// 海平面参考温度（开尔文 `K`）。
pub const DEFAULT_SEA_TEMP_K: f64 = 288.0;
/// 随海拔升高的默认温度递减率（`K`/格）。
pub const DEFAULT_TEMP_LAPSE_PER_BLOCK: f64 = 0.0065;
/// 大气温度下限钳制（开尔文 `K`）。
pub const DEFAULT_MIN_TEMP_K: f64 = 216.65;

/// 在特定 `(维度, 位置, 游戏时刻)` 采样得到的介质样本。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MediumSample {
    /// 水域波浪配置。用 [`Self::water_surface`] 结合地形静水高度求实际水面。
    pub waves: Waves,
    /// 采样游戏时刻（整数毫秒）。
    pub time_ms: u64,
    /// 采样点在惯性系中的位置（格）。
    pub position: [f64; 3],
    /// 采样点空气密度（项目质量单位/格³）。
    pub air_density: f64,
    /// 采样点水密度（项目质量单位/格³）。
    pub water_density: f64,
    /// 相对环境静压（无量纲：海平面参考态为 `1.0`，真空为 `0.0`）。
    pub ambient_pressure: f64,
    /// 环境温度（开尔文 `K`）。
    pub temperature_k: f64,
}

/// 多维度介质场查询接口。
pub trait MediumField {
    /// 查询 `(dim, pos, time_ms)` 处的介质样本。
    fn sample(&self, dim: &str, pos: [f64; 3], time_ms: u64) -> MediumSample;
}

/// 将非有限或负值安全归零，确保采样结果始终为有限非负数。
pub(crate) fn clean_non_neg(value: f64) -> f64 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

/// 校验单个物理标量必须为有限非负数。
pub(crate) fn check_non_neg(label: &str, value: f64) -> Result<(), PhysicsError> {
    if !value.is_finite() || value < 0.0 {
        return Err(PhysicsError::InvalidValue(format!(
            "{label}必须为有限非负数"
        )));
    }
    Ok(())
}

/// 均匀恒定介质场（适用于单元测试或显式均匀介质注入）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UniformMedium {
    /// 空气密度（项目质量单位/格³）。
    pub air_density: f64,
    /// 水密度（项目质量单位/格³）。
    pub water_density: f64,
    /// 相对环境静压（真空为 `0.0`）。
    pub ambient_pressure: f64,
    /// 环境温度（开尔文 `K`）。
    pub temperature_k: f64,
}

impl UniformMedium {
    /// 主世界海平面默认均匀介质。
    #[must_use]
    pub const fn overworld() -> Self {
        Self {
            air_density: DEFAULT_SEA_AIR_DENSITY,
            water_density: DEFAULT_WATER_DENSITY,
            ambient_pressure: 1.0,
            temperature_k: DEFAULT_SEA_TEMP_K,
        }
    }

    /// 真空均匀介质（空气密度、相对静压与温度均为 `0.0`，保留水密度配置）。
    #[must_use]
    pub const fn vacuum(water_density: f64) -> Self {
        Self {
            air_density: 0.0,
            water_density,
            ambient_pressure: 0.0,
            temperature_k: 0.0,
        }
    }

    /// 校验并构造均匀介质场。
    ///
    /// # Errors
    ///
    /// 任意字段为负数或非有限值时返回 [`PhysicsError::InvalidValue`]。
    pub fn new(
        air_density: f64,
        water_density: f64,
        ambient_pressure: f64,
        temperature_k: f64,
    ) -> Result<Self, PhysicsError> {
        check_non_neg("空气密度", air_density)?;
        check_non_neg("水密度", water_density)?;
        check_non_neg("环境静压", ambient_pressure)?;
        check_non_neg("环境温度", temperature_k)?;
        Ok(Self {
            air_density,
            water_density,
            ambient_pressure,
            temperature_k,
        })
    }
}

impl Default for UniformMedium {
    fn default() -> Self {
        Self::overworld()
    }
}

impl MediumField for UniformMedium {
    fn sample(&self, _dim: &str, pos: [f64; 3], time_ms: u64) -> MediumSample {
        MediumSample {
            waves: Waves::default(),
            time_ms,
            position: pos,
            air_density: clean_non_neg(self.air_density),
            water_density: clean_non_neg(self.water_density),
            ambient_pressure: clean_non_neg(self.ambient_pressure),
            temperature_k: clean_non_neg(self.temperature_k),
        }
    }
}

/// 按 [`DimensionId`] 登记的多维度介质场表；未登记维度回退至默认大气廓线。
#[derive(Clone, Debug, PartialEq)]
pub struct MediumTable {
    default_profile: AtmosphereProfile,
    by_dim: BTreeMap<String, AtmosphereProfile>,
}

impl MediumTable {
    /// 使用指定默认廓线创建空介质场表。
    #[must_use]
    pub fn new(default_profile: AtmosphereProfile) -> Self {
        Self {
            default_profile,
            by_dim: BTreeMap::new(),
        }
    }

    /// 登记或覆盖指定维度的大气廓线。
    pub fn set_dimension(&mut self, dim: DimensionId, profile: AtmosphereProfile) {
        self.by_dim.insert(dim.0, profile);
    }

    /// 查询指定维度对应的介质廓线；未登记时回退至默认廓线。
    #[must_use]
    pub fn get_dimension(&self, dim: &str) -> &AtmosphereProfile {
        self.by_dim.get(dim).unwrap_or(&self.default_profile)
    }
}

impl Default for MediumTable {
    fn default() -> Self {
        Self::new(AtmosphereProfile::overworld())
    }
}

impl MediumField for MediumTable {
    fn sample(&self, dim: &str, pos: [f64; 3], time_ms: u64) -> MediumSample {
        self.get_dimension(dim).sample(dim, pos, time_ms)
    }
}

/// 按理想气体近似计算热气/轻气相对环境空气的有效浮力密度差。
///
/// 公式：`rho_ambient * (1.0 - t_ambient_k / t_gas_k).max(0.0)`；非正或非有限输入安全返回 `0.0`。
#[must_use]
pub fn gas_buoyancy_delta(rho_ambient: f64, t_ambient_k: f64, t_gas_k: f64) -> f64 {
    let valid = rho_ambient.is_finite()
        && t_ambient_k.is_finite()
        && t_gas_k.is_finite()
        && rho_ambient > 0.0
        && t_ambient_k > 0.0
        && t_gas_k > 0.0;
    if !valid {
        return 0.0;
    }
    let ratio = 1.0 - t_ambient_k / t_gas_k;
    if !ratio.is_finite() || ratio <= 0.0 {
        0.0
    } else {
        clean_non_neg(rho_ambient * ratio)
    }
}
