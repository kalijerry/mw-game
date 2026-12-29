//! 大型涡轮转子与线圈材料阶梯规则。
//!
//! 根据转子与线圈材料等级计算最大转速、热效率、蒸汽消耗与预计输出，
//! 全部使用确定性整数运算，并提供窗口可直接展示的状态摘要。

/// 大型涡轮转子材料阶梯。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RotorMaterial {
    /// 钢转子：基础入门级。
    Steel,
    /// 钛合金转子：提升转速与输出。
    TitaniumAlloy,
    /// 碳化钨转子：高强度高转速。
    TungstenCarbide,
    /// 高温合金转子：顶级跃迁。
    Superalloy,
}

impl RotorMaterial {
    /// 所有转子材料按阶梯顺序排列。
    pub const ALL: [Self; 4] = [
        Self::Steel,
        Self::TitaniumAlloy,
        Self::TungstenCarbide,
        Self::Superalloy,
    ];

    /// 登记 id。
    pub const fn id(self) -> &'static str {
        match self {
            Self::Steel => "base:turbine_rotor_steel",
            Self::TitaniumAlloy => "base:turbine_rotor_titanium_alloy",
            Self::TungstenCarbide => "base:turbine_rotor_tungsten_carbide",
            Self::Superalloy => "base:turbine_rotor_superalloy",
        }
    }

    /// 界面显示名称。
    pub const fn label(self) -> &'static str {
        match self {
            Self::Steel => "钢转子",
            Self::TitaniumAlloy => "钛合金转子",
            Self::TungstenCarbide => "碳化钨转子",
            Self::Superalloy => "高温合金转子",
        }
    }

    /// 材料阶梯等级（`1..=4`）。
    pub const fn tier(self) -> u8 {
        match self {
            Self::Steel => 1,
            Self::TitaniumAlloy => 2,
            Self::TungstenCarbide => 3,
            Self::Superalloy => 4,
        }
    }

    /// 最大转速（转/分）。
    pub const fn max_rpm(self) -> u64 {
        match self {
            Self::Steel => 1_800,
            Self::TitaniumAlloy => 2_400,
            Self::TungstenCarbide => 3_000,
            Self::Superalloy => 3_600,
        }
    }

    /// 对基础发电输出的倍率（千分比，`1000` = `1.0x`）。
    pub const fn power_mult_permille(self) -> u64 {
        match self {
            Self::Steel => 1_000,
            Self::TitaniumAlloy => 1_500,
            Self::TungstenCarbide => 2_200,
            Self::Superalloy => 3_200,
        }
    }

    /// 对热效率的加成（百分点）。
    pub const fn efficiency_bonus_pct(self) -> u64 {
        match self {
            Self::Steel => 0,
            Self::TitaniumAlloy => 5,
            Self::TungstenCarbide => 10,
            Self::Superalloy => 15,
        }
    }
}

/// 大型涡轮线圈材料阶梯。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoilMaterial {
    /// 铜线圈：基础入门级。
    Copper,
    /// 银线圈：降低损耗。
    Silver,
    /// 铌合金线圈：高磁通输出。
    NiobiumAlloy,
    /// 超导线圈：顶级效率与输出。
    Superconductor,
}

impl CoilMaterial {
    /// 所有线圈材料按阶梯顺序排列。
    pub const ALL: [Self; 4] = [
        Self::Copper,
        Self::Silver,
        Self::NiobiumAlloy,
        Self::Superconductor,
    ];

    /// 登记 id。
    pub const fn id(self) -> &'static str {
        match self {
            Self::Copper => "base:turbine_coil_copper",
            Self::Silver => "base:turbine_coil_silver",
            Self::NiobiumAlloy => "base:turbine_coil_niobium_alloy",
            Self::Superconductor => "base:turbine_coil_superconductor",
        }
    }

    /// 界面显示名称。
    pub const fn label(self) -> &'static str {
        match self {
            Self::Copper => "铜线圈",
            Self::Silver => "银线圈",
            Self::NiobiumAlloy => "铌合金线圈",
            Self::Superconductor => "超导线圈",
        }
    }

    /// 材料阶梯等级（`1..=4`）。
    pub const fn tier(self) -> u8 {
        match self {
            Self::Copper => 1,
            Self::Silver => 2,
            Self::NiobiumAlloy => 3,
            Self::Superconductor => 4,
        }
    }

    /// 对发电输出的倍率（千分比，`1000` = `1.0x`）。
    pub const fn output_mult_permille(self) -> u64 {
        match self {
            Self::Copper => 1_000,
            Self::Silver => 1_250,
            Self::NiobiumAlloy => 1_650,
            Self::Superconductor => 2_200,
        }
    }

    /// 对热效率的加成（百分点）。
    pub const fn efficiency_bonus_pct(self) -> u64 {
        match self {
            Self::Copper => 0,
            Self::Silver => 4,
            Self::NiobiumAlloy => 8,
            Self::Superconductor => 12,
        }
    }
}

/// 大型涡轮装配规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurbineTierSpec {
    /// 转子材料。
    pub rotor: RotorMaterial,
    /// 线圈材料。
    pub coil: CoilMaterial,
    /// 基础满载输出（单位/秒）。
    pub base_output_per_s: u64,
    /// 基础热效率（百分比，`0..=100`）。
    pub base_efficiency_pct: u64,
    /// 基础满载蒸汽消耗（毫升/秒）。
    pub base_steam_ml_per_s: u64,
}

impl TurbineTierSpec {
    /// 创建涡轮装配规格。
    pub const fn new(
        rotor: RotorMaterial,
        coil: CoilMaterial,
        base_output_per_s: u64,
        base_efficiency_pct: u64,
        base_steam_ml_per_s: u64,
    ) -> Self {
        Self {
            rotor,
            coil,
            base_output_per_s,
            base_efficiency_pct,
            base_steam_ml_per_s,
        }
    }

    /// 与默认等离子涡轮基准对齐的装配规格。
    pub const fn standard(rotor: RotorMaterial, coil: CoilMaterial) -> Self {
        Self::new(rotor, coil, crate::power_fusion::TURBINE_CAP, 70, 6_000)
    }

    /// 当前材料组合的最大转速（转/分）。
    pub const fn max_rpm(&self) -> u64 {
        self.rotor.max_rpm()
    }

    /// 当前材料组合的热效率（百分比，上限 `100`）。
    pub const fn thermal_efficiency_pct(&self) -> u64 {
        let sum = self
            .base_efficiency_pct
            .saturating_add(self.rotor.efficiency_bonus_pct())
            .saturating_add(self.coil.efficiency_bonus_pct());
        if sum > 100 {
            100
        } else {
            sum
        }
    }

    /// 在给定蒸汽负载百分比（`0..=100`）下计算当前转速、热效率与预计输出。
    pub fn evaluate(&self, steam_load_pct: u8) -> TurbineReading {
        let load = u64::from(steam_load_pct.min(100));
        let max_rpm = self.max_rpm();
        let rpm = max_rpm.saturating_mul(load) / 100;
        let efficiency = self.thermal_efficiency_pct();
        let scaled_base = u128::from(self.base_output_per_s)
            * u128::from(self.rotor.power_mult_permille())
            * u128::from(self.coil.output_mult_permille())
            / 1_000_000;
        let output_per_s =
            crate::bounded(scaled_base * u128::from(efficiency) * u128::from(load) / 10_000);
        let steam_consumed_ml_per_s = self.base_steam_ml_per_s.saturating_mul(load) / 100;
        TurbineReading {
            rotor: self.rotor,
            coil: self.coil,
            rpm,
            max_rpm,
            thermal_efficiency_pct: efficiency,
            output_per_s,
            steam_consumed_ml_per_s,
        }
    }
}

/// 大型涡轮运行读数，可直接用于窗口展示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurbineReading {
    /// 当前转子材料。
    pub rotor: RotorMaterial,
    /// 当前线圈材料。
    pub coil: CoilMaterial,
    /// 当前转速（转/分）。
    pub rpm: u64,
    /// 最大转速（转/分）。
    pub max_rpm: u64,
    /// 热效率（百分比）。
    pub thermal_efficiency_pct: u64,
    /// 预计输出（单位/秒）。
    pub output_per_s: u64,
    /// 当前蒸汽消耗（毫升/秒）。
    pub steam_consumed_ml_per_s: u64,
}

impl TurbineReading {
    /// 生成窗口直观显示的中文状态摘要。
    pub fn status_line(&self) -> String {
        format!(
            "{} + {} | 转速 {}/{} rpm | 热效率 {}% | 预计输出 {} 单位/秒",
            self.rotor.label(),
            self.coil.label(),
            self.rpm,
            self.max_rpm,
            self.thermal_efficiency_pct,
            self.output_per_s,
        )
    }
}
