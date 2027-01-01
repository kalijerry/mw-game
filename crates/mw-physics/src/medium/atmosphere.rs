//! 沿高度分层的大气与水体介质廓线实现（决策 0013，默认系数待实机校准）。
use super::{
    check_non_neg, clean_non_neg, MediumField, MediumSample, DEFAULT_BASE_Y, DEFAULT_CUTOFF_ALT,
    DEFAULT_MIN_TEMP_K, DEFAULT_SCALE_HEIGHT, DEFAULT_SEA_AIR_DENSITY, DEFAULT_SEA_TEMP_K,
    DEFAULT_TAPER_START, DEFAULT_TEMP_LAPSE_PER_BLOCK, DEFAULT_WATER_DENSITY,
};
use crate::types::PhysicsError;

/// 沿高度分层的大气与水体介质廓线。
///
/// 相对静压按 `(air_density / rho_0) * (temperature_k / sea_temp_k)` 计算，真空为 `0.0`。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtmosphereProfile {
    /// 参考海拔处的空气密度 `rho_0`（项目质量单位/格³）。
    pub rho_0: f64,
    /// 海平面参考海拔 `base_y`（格）。
    pub base_y: f64,
    /// 指数衰减标高 `scale_height`（格，须为正有限值）。
    pub scale_height: f64,
    /// 平滑衰减起点 `taper_start`（格）。
    pub taper_start: f64,
    /// 真空截断高度 `cutoff_alt`（格，`y >= cutoff_alt` 时空气密度为 `0.0`）。
    pub cutoff_alt: f64,
    /// 水密度（项目质量单位/格³）。
    pub water_density: f64,
    /// 参考海拔处的环境温度（开尔文 `K`）。
    pub sea_temp_k: f64,
    /// 随高度上升的温度递减率（`K`/格）。
    pub temp_lapse_per_block: f64,
    /// 最低环境温度钳制（开尔文 `K`）。
    pub min_temp_k: f64,
}

impl AtmosphereProfile {
    /// 主世界默认大气廓线（数值见决策 0013，待实机校准）。
    #[must_use]
    pub const fn overworld() -> Self {
        Self {
            rho_0: DEFAULT_SEA_AIR_DENSITY,
            base_y: DEFAULT_BASE_Y,
            scale_height: DEFAULT_SCALE_HEIGHT,
            taper_start: DEFAULT_TAPER_START,
            cutoff_alt: DEFAULT_CUTOFF_ALT,
            water_density: DEFAULT_WATER_DENSITY,
            sea_temp_k: DEFAULT_SEA_TEMP_K,
            temp_lapse_per_block: DEFAULT_TEMP_LAPSE_PER_BLOCK,
            min_temp_k: DEFAULT_MIN_TEMP_K,
        }
    }

    /// 轨道/深空真空廓线：空气密度与环境静压恒为 `0.0`，保留水密度配置。
    #[must_use]
    pub const fn vacuum(water_density: f64) -> Self {
        Self {
            rho_0: 0.0,
            base_y: 0.0,
            scale_height: 1.0,
            taper_start: 0.0,
            cutoff_alt: 0.0,
            water_density,
            sea_temp_k: 0.0,
            temp_lapse_per_block: 0.0,
            min_temp_k: 0.0,
        }
    }

    /// 校验廓线参数是否有限且满足单调高度区间与温度约束。
    ///
    /// # Errors
    ///
    /// 参数非有限、物理量越界或 `base_y > taper_start > cutoff_alt`、`min_temp_k > sea_temp_k`
    /// 时返回 [`PhysicsError::InvalidValue`]。
    pub fn validate(&self) -> Result<(), PhysicsError> {
        for (label, val) in [
            ("海平面空气密度", self.rho_0),
            ("水密度", self.water_density),
            ("参考温度", self.sea_temp_k),
            ("温度递减率", self.temp_lapse_per_block),
            ("最低温度", self.min_temp_k),
        ] {
            check_non_neg(label, val)?;
        }
        if !self.scale_height.is_finite() || self.scale_height <= 0.0 {
            return Err(PhysicsError::InvalidValue("标高必须为正有限数".into()));
        }
        if !self.base_y.is_finite() || !self.taper_start.is_finite() || !self.cutoff_alt.is_finite()
        {
            return Err(PhysicsError::InvalidValue(
                "高度边界参数必须为有限数".into(),
            ));
        }
        if self.base_y > self.taper_start || self.taper_start > self.cutoff_alt {
            return Err(PhysicsError::InvalidValue(
                "高度边界必须满足 base_y <= taper_start <= cutoff_alt".into(),
            ));
        }
        if self.min_temp_k > self.sea_temp_k {
            return Err(PhysicsError::InvalidValue(
                "最低温度不能高于参考温度".into(),
            ));
        }
        Ok(())
    }

    /// 计算高度 `y` 处的空气密度（非有限或非法配置时安全返回 `0.0`）。
    #[must_use]
    pub fn air_density_at(&self, y: f64) -> f64 {
        let rho_0 = clean_non_neg(self.rho_0);
        let finite_cfg = y.is_finite()
            && self.base_y.is_finite()
            && self.scale_height.is_finite()
            && self.scale_height > 0.0
            && self.taper_start.is_finite()
            && self.cutoff_alt.is_finite();
        if rho_0 == 0.0 || !finite_cfg || y >= self.cutoff_alt {
            return 0.0;
        }
        if y <= self.base_y {
            return rho_0;
        }
        let raw = rho_0 * (-(y - self.base_y) / self.scale_height).exp();
        if !raw.is_finite() || raw <= 0.0 {
            return 0.0;
        }
        if y <= self.taper_start {
            return raw;
        }
        let span = self.cutoff_alt - self.taper_start;
        if span <= 0.0 {
            return 0.0;
        }
        let s = ((y - self.taper_start) / span).clamp(0.0, 1.0);
        clean_non_neg(raw * (1.0 - s * s * (3.0 - 2.0 * s)))
    }

    /// 计算高度 `y` 处的环境温度（开尔文 `K`，含最低温限与非负安全钳制）。
    #[must_use]
    pub fn temperature_at(&self, y: f64) -> f64 {
        let sea = clean_non_neg(self.sea_temp_k);
        let floor = clean_non_neg(self.min_temp_k).min(sea);
        if sea == 0.0 || !y.is_finite() || !self.base_y.is_finite() {
            return floor;
        }
        let lapse = clean_non_neg(self.temp_lapse_per_block);
        let dz = (y - self.base_y).max(0.0);
        (sea - lapse * dz).max(floor)
    }
}

impl Default for AtmosphereProfile {
    fn default() -> Self {
        Self::overworld()
    }
}

impl MediumField for AtmosphereProfile {
    fn sample(&self, _dim: &str, pos: [f64; 3], time_ms: u64) -> MediumSample {
        let y = pos[1];
        let air_density = self.air_density_at(y);
        let water_density = clean_non_neg(self.water_density);
        let rho_0 = clean_non_neg(self.rho_0);
        let sea_temp = clean_non_neg(self.sea_temp_k);
        let temperature_k = if rho_0 > 0.0 {
            self.temperature_at(y)
        } else {
            0.0
        };
        let ambient_pressure = if air_density > 0.0 && sea_temp > 0.0 && temperature_k > 0.0 {
            clean_non_neg((air_density / rho_0) * (temperature_k / sea_temp))
        } else {
            0.0
        };
        MediumSample {
            waves: super::Waves::default(),
            time_ms,
            position: pos,
            air_density,
            water_density,
            ambient_pressure,
            temperature_k,
        }
    }
}
