//! 远征行囊的格位、液体储罐、归属校验与手工合成限制。
use crate::{pack::valid_slots, Slot, WearError, WearState};
use serde::{Deserialize, Serialize};
/// 远征行囊的固定物品格数。
pub const EXPED_SLOTS: usize = 24;
/// 单个液体储罐的最大容量（毫升）。
pub const TANK_ML: u32 = 8000;
/// 单次加油消耗的燃油量（毫升）。
pub const REFUEL_ML: u32 = 1000;
/// 远征行囊自带合成网格的边长。
pub const GRID_SIDE: usize = 3;

/// 远征行囊储罐支持的液体种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Liquid {
    /// 水。
    Water,
    /// 燃油。
    Fuel,
    /// 冷却液。
    Coolant,
}
/// 归属单一玩家的远征行囊，包含固定物品格与两个液体储罐。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expedition {
    /// 行囊内的物品槽位数组。
    pub slots: [Slot; EXPED_SLOTS],
    tanks: [Option<(Liquid, u32)>; 2],
    owner: u64,
}
impl WearState for Expedition {
    fn valid(&self) -> bool {
        valid_slots(&self.slots)
            && self
                .tanks
                .iter()
                .flatten()
                .all(|(_, n)| (1..=TANK_ML).contains(n))
    }
}
impl Expedition {
    /// 为指定归属玩家创建空的远征行囊。
    pub fn new(owner: u64) -> Self {
        Self {
            slots: Default::default(),
            tanks: [None; 2],
            owner,
        }
    }
    /// 查询指定编号储罐中的液体种类与剩余毫升数。
    pub fn tank(&self, tank: usize) -> Option<(Liquid, u32)> {
        self.tanks.get(tank).copied().flatten()
    }
    /// 向指定储罐注入液体，返回实际加入的毫升数；单罐仅限一种液体。
    pub fn fill(&mut self, tank: usize, liq: Liquid, ml: u32) -> Result<u32, WearError> {
        let slot = self
            .tanks
            .get_mut(tank)
            .ok_or(WearError::NotAllowed("无此储罐"))?;
        let (kind, n) = slot.unwrap_or((liq, 0));
        if kind != liq {
            return Err(WearError::NotAllowed("一罐一种液体"));
        }
        let added = ml.min(TANK_ML - n);
        if added > 0 {
            *slot = Some((liq, n + added));
        }
        Ok(added)
    }
    /// 从指定储罐抽取一次 [`REFUEL_ML`] 燃油；非燃油或储量不足时返回错误。
    pub fn refuel(&mut self, tank: usize) -> Result<u32, WearError> {
        let slot = self
            .tanks
            .get_mut(tank)
            .ok_or(WearError::NotAllowed("无此储罐"))?;
        let Some((Liquid::Fuel, ml)) = *slot else {
            return Err(WearError::Empty("燃油不足"));
        };
        let left = ml
            .checked_sub(REFUEL_ML)
            .ok_or(WearError::Empty("燃油不足"))?;
        *slot = (left > 0).then_some((Liquid::Fuel, left));
        Ok(REFUEL_ML)
    }
    /// 判断给定玩家标识是否为行囊归属者并有权打开。
    pub fn can_open(&self, who: u64) -> bool {
        who == self.owner
    }
    /// 判断配方是否允许在行囊中手工合成；仅非机器配方允许。
    pub fn hand_craft_only(is_machine_recipe: bool) -> bool {
        !is_machine_recipe
    }
}
