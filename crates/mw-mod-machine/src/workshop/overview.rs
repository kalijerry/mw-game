//! 控制台看的加工机器只读汇总：范围内几台在转，停着的按原因分组。不改动任何机器。

use super::Workshop;
use mw_machine::Diagnosis;
use mw_world::{delta, BlockPos};
use std::collections::BTreeMap;

/// 一台加工机器停着的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MachineStall {
    /// 电网没给够。
    NoPower,
    /// 缺料。
    Missing,
    /// 产物放不下。
    OutputBlocked,
    /// 流体罐放不下，或装着别的流体。
    Tank,
    /// 机器等级做不了。
    Tier,
    /// 缺控制柜一类配套。
    Unserved,
    /// 被开关停下。
    Switched,
    /// 空着，没有要做的配方。
    Empty,
}

impl MachineStall {
    /// 要人去处理的停工；关停和空着不算。
    pub fn needs_attention(self) -> bool {
        !matches!(self, Self::Switched | Self::Empty)
    }

    fn of(d: &Diagnosis) -> Option<Self> {
        Some(match d {
            Diagnosis::Running => return None,
            Diagnosis::NoPower(_) => Self::NoPower,
            Diagnosis::Missing(_) => Self::Missing,
            Diagnosis::OutputBlocked(_) => Self::OutputBlocked,
            Diagnosis::FluidBlocked(_) | Diagnosis::TankOccupied(_) => Self::Tank,
            Diagnosis::TierTooLow => Self::Tier,
            Diagnosis::Unserved | Diagnosis::Crowded | Diagnosis::Unsteady => Self::Unserved,
            Diagnosis::Switched => Self::Switched,
            Diagnosis::NoRecipe => Self::Empty,
        })
    }
}

/// 范围内加工机器的合计。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MachineOverview {
    /// 范围内的台数。
    pub total: u32,
    /// 正在生产的台数。
    pub running: u32,
    /// 停着的，按原因排序：原因、台数、其中一台的位置。
    pub idle: Vec<(MachineStall, u32, BlockPos)>,
}

impl MachineOverview {
    /// 有没有要人去处理的停工。
    pub fn needs_attention(&self) -> bool {
        self.idle.iter().any(|&(why, ..)| why.needs_attention())
    }
}

impl Workshop {
    /// `center` 各轴 `radius` 以内、`allowed` 准许的机器汇总。只数已载入的机器。
    pub fn overview(
        &self,
        center: BlockPos,
        radius: i32,
        allowed: impl Fn(BlockPos) -> bool,
    ) -> MachineOverview {
        let near = |a, b| delta(a, b).unsigned_abs() <= radius.unsigned_abs();
        let mut positions: Vec<BlockPos> = self
            .factory
            .machines
            .positions()
            .into_iter()
            .filter(|p| near(p.x, center.x) && near(p.y, center.y) && near(p.z, center.z))
            .filter(|&p| allowed(p))
            .collect();
        positions.sort_unstable();
        let mut view = MachineOverview::default();
        let mut groups: BTreeMap<MachineStall, (u32, BlockPos)> = BTreeMap::new();
        for pos in positions {
            let Some(d) = self.diagnose(pos) else {
                continue;
            };
            view.total += 1;
            match MachineStall::of(&d) {
                None => view.running += 1,
                Some(why) => groups.entry(why).or_insert((0, pos)).0 += 1,
            }
        }
        view.idle = groups.into_iter().map(|(w, (n, p))| (w, n, p)).collect();
        view
    }
}
