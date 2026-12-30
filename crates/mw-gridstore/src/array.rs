//! 多单元储能阵列的结构配置、单元规格与容量查询。
use crate::{port_cap, Mu, Units};
mod flow;
mod save;

/// 阵列储能单元规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitSpec {
    /// 单元登记 id。
    pub id: &'static str,
    /// 安装所需的最低结构外壳等级。
    pub min_shell: u8,
    /// 单个单元的容量（单位）。
    pub capacity_units: u64,
    /// 单个单元的自放电率（单位/秒）。
    pub leak: Units,
}
/// 预设的三档阵列储能单元规格（3、5、7 级）。
pub const UNITS: [UnitSpec; 3] = [
    UnitSpec {
        id: "array_cell_t3",
        min_shell: 3,
        capacity_units: 2_000_000,
        leak: 1,
    },
    UnitSpec {
        id: "array_cell_t5",
        min_shell: 5,
        capacity_units: 20_000_000,
        leak: 5,
    },
    UnitSpec {
        id: "array_cell_t7",
        min_shell: 7,
        capacity_units: 200_000_000,
        leak: 20,
    },
];

/// 储能阵列装配或接入端口时的错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrayError {
    /// 外壳等级低于单元要求。
    ShellTooLow {
        /// 单元要求的最低外壳等级。
        need: u8,
    },
    /// 端口规格非法或与接入网段能级不匹配。
    PortTierMismatch,
    /// 阵列已损坏、单元索引无效或计数/容量溢出。
    Broken,
}
/// 由结构外壳、储能单元和能量口组成的储能阵列。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Array {
    shell: u8,
    counts: [u32; 3],
    ports: [u32; 8],
    stored: Mu,
    broken: bool,
}
/// 储能阵列在给定输入、输出下的只读状态视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrayView {
    /// 总容量（毫单位）。
    pub capacity_mu: Mu,
    /// 当前存量（毫单位）。
    pub stored_mu: Mu,
    /// 最大充电功率（单位/秒）。
    pub max_charge: Units,
    /// 最大放电功率（单位/秒）。
    pub max_discharge: Units,
    /// 每小时自放电量（单位）。
    pub leak_per_hour: u64,
    /// 满电时仅靠自放电耗尽的估算毫秒数；无自放电时为 `None`。
    pub hold_ms_full: Option<u64>,
    /// 按当前输入输出推进 1 毫秒估算的净变化率（单位/秒，正充负放）。
    pub net_per_s: i64,
    /// 预计充满或放空的毫秒数；损坏、零容量或处于稳态时为 `None`。
    pub time_to_full_or_empty_ms: Option<u64>,
}
/// 单次推进结算的能量明细（毫单位）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArrayStep {
    /// 充入储能池的毫单位。
    pub charged_mu: Mu,
    /// 从储能池放出的毫单位。
    pub discharged_mu: Mu,
    /// 因自放电损耗的毫单位。
    pub leaked_mu: Mu,
    /// 空池时直接直通的毫单位（不计作充放电）。
    pub passed_through_mu: Mu,
}

impl Array {
    /// 用指定外壳等级新建空阵列（等级超过 7 按 7 计）。
    pub fn new(shell_tier: u8) -> Self {
        Self {
            shell: shell_tier.min(7),
            counts: [0; 3],
            ports: [0; 8],
            stored: 0,
            broken: false,
        }
    }
    /// 按 [`UNITS`] 下标安装一个储能单元。
    pub fn add_unit(&mut self, unit: usize) -> Result<(), ArrayError> {
        let spec = UNITS.get(unit).ok_or(ArrayError::Broken)?;
        if self.broken {
            return Err(ArrayError::Broken);
        }
        if spec.min_shell > self.shell {
            return Err(ArrayError::ShellTooLow {
                need: spec.min_shell,
            });
        }
        self.capacity_mu()
            .checked_add(spec.capacity_units * 1000)
            .ok_or(ArrayError::Broken)?;
        self.counts[unit] = self.counts[unit].checked_add(1).ok_or(ArrayError::Broken)?;
        Ok(())
    }
    /// 添加与自身能级一致的能量口（`tier`、`width`）。
    pub fn add_port(&mut self, tier: u8, width: u8) -> Result<(), ArrayError> {
        self.connect_port(tier, width, tier)
    }
    /// 添加能量口并校验与目标网段能级 `segment_tier` 是否一致。
    pub fn connect_port(
        &mut self,
        tier: u8,
        width: u8,
        segment_tier: u8,
    ) -> Result<(), ArrayError> {
        if self.broken {
            return Err(ArrayError::Broken);
        }
        if port_cap(tier, width) == 0 || tier != segment_tier {
            return Err(ArrayError::PortTierMismatch);
        }
        let w = &mut self.ports[tier as usize];
        *w = w.checked_add(u32::from(width)).ok_or(ArrayError::Broken)?;
        Ok(())
    }
    /// 设置阵列损坏状态；损坏时功率归零并冻结推进。
    pub fn set_broken(&mut self, broken: bool) {
        self.broken = broken
    }
    /// 设置当前存量（毫单位），超过总容量时截断。
    pub fn set_stored_mu(&mut self, mu: Mu) {
        self.stored = mu.min(self.capacity_mu())
    }
    /// 返回当前存量（毫单位）。
    pub fn stored_mu(&self) -> Mu {
        self.stored
    }
    /// 返回当前总容量（毫单位）。
    pub fn capacity_mu(&self) -> Mu {
        UNITS
            .iter()
            .zip(self.counts)
            .map(|(s, n)| s.capacity_units * 1000 * u64::from(n))
            .sum()
    }
    fn leak(&self) -> Units {
        UNITS
            .iter()
            .zip(self.counts)
            .map(|(s, n)| s.leak * u64::from(n))
            .sum()
    }
    fn power(&self) -> Units {
        if self.broken {
            return 0;
        }
        self.ports
            .iter()
            .enumerate()
            .map(|(t, &n)| crate::rated(t as u8) * u64::from(n))
            .sum()
    }
}
