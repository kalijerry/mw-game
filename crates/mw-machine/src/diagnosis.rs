//! 停工诊断：一台机器现在为什么不在生产。
//!
//! 单机界面、世界里的提示和服务端的窗口查询都从这里取原因，宿主只负责翻成文字或颜色，
//! 不自己推断。自动排产只在料够时才下单，所以缺料时机器上往往没有订单；这时由调用方给出
//! 这台机器能做的配方，这里挑出玩家最可能想做的那条并列出缺哪种、差多少。

use crate::machine::{Block, Machine};
use crate::recipe::{FluidId, ItemId, Recipe};
use mw_power::Wait;

/// 缺的东西是物品还是流体。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resource {
    /// 物品，单位为件。
    Item(ItemId),
    /// 流体，单位为毫升。
    Fluid(FluidId),
}

/// 做一批还缺的一种料。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortfall {
    /// 缺哪种。
    pub what: Resource,
    /// 现有量。
    pub have: u32,
    /// 做一批需要的量。
    pub need: u32,
}

/// 机器的停工诊断。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Diagnosis {
    /// 在生产，或下一步就开工。
    Running,
    /// 料齐了但电网没给够。
    NoPower(Wait),
    /// 缺料，按配方里的顺序，物品在前、流体在后。
    Missing(Vec<Shortfall>),
    /// 输出槽放不下这种产物：没人取走，或下游堵住了。
    OutputBlocked(ItemId),
    /// 要进流体的罐里装着别的流体，这条配方要的进不来。
    TankOccupied(FluidId),
    /// 输出罐放不下这种流体。
    FluidBlocked(FluidId),
    /// 机器等级做不了这条配方。
    TierTooLow,
    /// 定不下要做哪条配方：没放料，也没指定。
    NoRecipe,
    /// 被开关件停机，库存和进度保留。
    Switched,
    /// 旁边缺控制柜、配电柜一类配套；缺哪样由宿主查。
    Unserved,
    /// 这条配方要隔离区，旁边挤着别的机器。
    Crowded,
    /// 附近冷热不稳，指定的做法做不了。
    Unsteady,
}

impl Machine {
    /// 电网接线点，和这台机器接得上的电压档：`(接线点, 最低, 最高)`。最低为 0 表示没有下限。
    pub fn voltage_range(&self) -> (usize, u8, u8) {
        let min = self.candidate().map_or(0, |(_, tier)| tier);
        (self.port.node, min, self.tier)
    }

    /// 还有空工位时，检查给定配方的新批次会被哪个流体出口拦住。
    /// 只读当前罐体和在制批次的预留，可与缺料等其他限制同时成立。
    pub fn next_batch_fluid_output_block(&self, recipe: &Recipe) -> Option<FluidId> {
        if self.is_blocked() || self.batches.len() >= self.slots {
            return None;
        }
        recipe
            .fluids
            .outputs
            .iter()
            .enumerate()
            .find_map(|(index, &(fluid, amount))| {
                let room = self.fluid_output_room(index, fluid)?;
                (room < amount.max(1)).then_some(fluid)
            })
    }

    /// 诊断当前状态。`candidates` 是没有订单时可考虑的配方，按优先顺序排列。
    pub fn diagnose<'a>(&self, candidates: impl IntoIterator<Item = &'a Recipe>) -> Diagnosis {
        let powered = |wait| match wait {
            Wait::None => Diagnosis::Running,
            wait => Diagnosis::NoPower(wait),
        };
        if self.is_blocked() {
            return match self.stopped() {
                Block::Unserved => Diagnosis::Unserved,
                _ => Diagnosis::Switched,
            };
        }
        if !self.batches.is_empty() {
            return powered(self.last_wait);
        }
        match self.startable() {
            Ok(_) => powered(self.last_wait),
            Err(Block::TierTooLow) => Diagnosis::TierTooLow,
            Err(Block::OutputFull(item)) => Diagnosis::OutputBlocked(item),
            Err(Block::FluidFull(fluid)) => Diagnosis::FluidBlocked(fluid),
            Err(Block::SlotsBusy) => Diagnosis::Running,
            Err(Block::Switched) => Diagnosis::Switched,
            Err(Block::Unserved) => Diagnosis::Unserved,
            Err(Block::Crowded) => Diagnosis::Crowded,
            Err(Block::Unsteady) => Diagnosis::Unsteady,
            Err(Block::MissingInput(_) | Block::MissingFluid(_)) => match &self.order {
                Some(order) => self.blocked_on(&order.recipe),
                None => Diagnosis::NoRecipe,
            },
            Err(Block::NoOrder) => self
                .intended(candidates)
                .map_or(Diagnosis::NoRecipe, |r| self.blocked_on(r)),
        }
    }

    /// 没有订单时玩家最可能想做的配方：指定的那条；否则已经放了部分料、缺得最少的那条；
    /// 否则只有一条可做时就是它。
    fn intended<'a>(&self, candidates: impl IntoIterator<Item = &'a Recipe>) -> Option<&'a Recipe> {
        let mut count = 0;
        let mut only = None;
        let mut best: Option<(usize, &Recipe)> = None;
        for r in candidates {
            if self.choice == Some(r.id) {
                return Some(r);
            }
            count += 1;
            only = Some(r);
            let held = r.inputs.iter().any(|&(i, _)| self.input.count(i) > 0)
                || r.fluids
                    .inputs
                    .iter()
                    .enumerate()
                    .any(|(at, &(f, _))| self.tank_holds(at, f) > 0);
            let missing = self.shortfalls(r).len();
            if held && best.is_none_or(|(n, _)| missing < n) {
                best = Some((missing, r));
            }
        }
        best.map(|(_, r)| r).or(only.filter(|_| count == 1))
    }

    fn tank_holds(&self, at: usize, fluid: FluidId) -> u32 {
        self.tanks_in
            .get(at)
            .and_then(|t| t.read().unwrap_or_else(|e| e.into_inner()).contents())
            .filter(|&(id, _)| id == fluid)
            .map_or(0, |(_, ml)| ml)
    }

    /// 配方要的流体该进的罐里，现在装着的别的流体。
    fn occupied(&self, r: &Recipe) -> Option<FluidId> {
        r.fluids
            .inputs
            .iter()
            .enumerate()
            .find_map(|(at, &(want, _))| {
                let tank = self.tanks_in.get(at)?;
                let held = tank.read().unwrap_or_else(|e| e.into_inner()).contents();
                held.filter(|&(id, ml)| id != want && ml > 0)
                    .map(|(id, _)| id)
            })
    }

    fn shortfalls(&self, r: &Recipe) -> Vec<Shortfall> {
        let items = r.inputs.iter().map(|&(i, need)| Shortfall {
            what: Resource::Item(i),
            have: self.input.count(i),
            need,
        });
        let fluids = r
            .fluids
            .inputs
            .iter()
            .enumerate()
            .map(|(at, &(f, need))| Shortfall {
                what: Resource::Fluid(f),
                have: self.tank_holds(at, f),
                need,
            });
        items.chain(fluids).filter(|s| s.have < s.need).collect()
    }

    /// 按给定配方说明开不了工的原因；料齐、放得下时视为下一步就开工。
    fn blocked_on(&self, r: &Recipe) -> Diagnosis {
        if r.min_tier > self.tier {
            return Diagnosis::TierTooLow;
        }
        if let Some(other) = self.occupied(r) {
            return Diagnosis::TankOccupied(other);
        }
        let missing = self.shortfalls(r);
        if !missing.is_empty() {
            return Diagnosis::Missing(missing);
        }
        r.outputs
            .iter()
            .find(|&&(i, n)| self.output.space(i) < n)
            .map_or(Diagnosis::Running, |&(i, _)| Diagnosis::OutputBlocked(i))
    }
}
