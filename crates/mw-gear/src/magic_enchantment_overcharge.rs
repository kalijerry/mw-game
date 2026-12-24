//! 工具模块与超限：普通上限、超限台、超限成本，以及丰采、自熔、精取、谐修与护甲模块。
//!
//! 数值只取登记册说明列：速度、范围、耐久节省普通上限 3 级，丰采 2 级；超限至多 2 级，
//! 每工具超限合计不超过 3；超限一级成本刚 16、炽 16，二级刚 32、炽 32，拆下返还一半；
//! 丰采每 4 次采掘 +1 份；自熔多耗 1、精取多耗 2 点耐久；谐修每 30 秒耗刚 1 修复 1 点；
//! 护甲模块位每件 2 个。全部整数，无随机，只看游戏毫秒。

use std::collections::BTreeMap;
mod smelt_wear_ops;
pub use smelt_wear_ops::precise_wear;
pub use smelt_wear_ops::smelt_wear;

/// 单个模块可超限的最多级数。
pub const OVER_PER_MODULE: u8 = 2;
/// 每件工具超限级数合计上限。
pub const OVER_PER_TOOL: u8 = 3;
/// 丰采：每多少次采掘多 1 份产出。
pub const YIELD_EVERY: u32 = 4;
/// 自熔每次多耗的耐久。
pub const SMELT_EXTRA_WEAR: u32 = 1;
/// 精取每次多耗的耐久。
pub const PRECISE_EXTRA_WEAR: u32 = 2;
/// 谐修的修复周期（游戏毫秒）。
pub const MEND_PERIOD_MS: u32 = 30_000;
/// 每件谐织盔甲的模块位数。
pub const ARMOR_MODULE_SLOTS: usize = 2;

/// 有等级的工具模块。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Leveled {
    /// 采掘速度。
    Speed,
    /// 范围。
    Range,
    /// 耐久节省。
    Save,
    /// 丰采。
    Yield,
}

impl Leveled {
    /// 普通上限级数。
    pub fn normal_cap(self) -> u8 {
        if self == Leveled::Yield {
            2
        } else {
            3
        }
    }
}

/// 超限成本：刚与炽的数量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    /// 刚。
    pub rigid: u32,
    /// 炽。
    pub heat: u32,
}

/// 第 `step`（1 或 2）级超限的成本；其他级数没有。
pub fn overcharge_cost(step: u8) -> Option<Cost> {
    match step {
        1 => Some(Cost {
            rigid: 16,
            heat: 16,
        }),
        2 => Some(Cost {
            rigid: 32,
            heat: 32,
        }),
        _ => None,
    }
}

/// 拆下超限二级的返还：成本的一半。一级拆下说明列没写，返回 `None`。
pub fn overcharge_refund(step: u8) -> Option<Cost> {
    (step == 2)
        .then(|| overcharge_cost(2))
        .flatten()
        .map(|c| Cost {
            rigid: c.rigid / 2,
            heat: c.heat / 2,
        })
}

/// 设置模块等级的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LevelError {
    /// 超过普通上限需要超限台。
    NeedsTable,
    /// 单个模块超限超过 2 级。
    OverModule,
    /// 整件工具超限合计超过 3 级。
    OverTool,
}

/// 一件工具上的有等级模块。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolModules {
    levels: BTreeMap<Leveled, u8>,
}

impl ToolModules {
    /// 没有模块的工具。
    pub fn new() -> ToolModules {
        ToolModules::default()
    }

    /// 某模块当前等级。
    pub fn level(&self, m: Leveled) -> u8 {
        self.levels.get(&m).copied().unwrap_or(0)
    }

    /// 整件工具已用的超限级数。
    pub fn over_used(&self) -> u8 {
        self.levels
            .iter()
            .map(|(m, l)| l.saturating_sub(m.normal_cap()))
            .sum()
    }

    /// 把模块设为 `level` 级；超过普通上限的部分要在超限台（`at_table`）操作。
    /// 失败不改状态。
    pub fn set_level(&mut self, m: Leveled, level: u8, at_table: bool) -> Result<(), LevelError> {
        let over = level.saturating_sub(m.normal_cap());
        if over > 0 && !at_table {
            return Err(LevelError::NeedsTable);
        }
        if over > OVER_PER_MODULE {
            return Err(LevelError::OverModule);
        }
        let others = self.over_used() - self.level(m).saturating_sub(m.normal_cap());
        if others + over > OVER_PER_TOOL {
            return Err(LevelError::OverTool);
        }
        self.levels.insert(m, level);
        Ok(())
    }
}

/// 丰采计数：每采掘 4 次，第 4 次额外 +1 份，确定性。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct YieldCounter {
    count: u32,
}

impl YieldCounter {
    /// 采掘一次，返回这次额外的份数（0 或 1）。
    pub fn mine(&mut self) -> u32 {
        self.count += 1;
        if self.count % YIELD_EVERY == 0 {
            1
        } else {
            0
        }
    }
}

/// 谐修计时：背包有谐导棒时每 30 秒耗刚 1、修复 1 点耐久。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mend {
    acc_ms: u32,
}

/// 护甲部位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// 头盔。
    Helmet,
    /// 护腿。
    Leggings,
    /// 靴子。
    Boots,
}

/// 护甲模块。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmorModule {
    /// 缓冲：靴子，免摔落伤害。
    Cushion,
    /// 水行：头盔，水下呼吸 ×3。
    Gill,
    /// 疾行：护腿，步行速度 +10%。
    Pace,
}

/// 装护甲模块的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArmorError {
    /// 模块不适用于这个部位。
    WrongPiece,
    /// 两个模块位已满。
    Full,
}

/// 一件谐织盔甲上的模块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmorPiece {
    piece: Piece,
    mods: Vec<ArmorModule>,
}
