//! 支线内部要从第二个输出罐接的管：找出是哪几节。

use super::layout::Layout;
use super::nested::edge;
use super::Plan;
use crate::bot::{Bot, Stuck};
use mw_world::BlockPos;

impl Bot {
    /// 版面里主格的顺序是支线在前，和这里一致。返回管的位置和罐号。
    pub(super) fn taps(&self, line: &Plan, plan: &Layout) -> Vec<([i32; 3], u8, bool)> {
        let stages = line.sides.iter().flat_map(|side| {
            let nested = side
                .nested
                .iter()
                .flat_map(|s| &s.stages)
                .map(|s| (s, true));
            nested.chain(side.stages.iter().map(|s| (s, false)))
        });
        stages
            .zip(&plan.homes)
            .filter(|((s, _), _)| s.feed > 1)
            .map(|((s, west), home)| {
                let step = if west { -1 } else { 1 };
                let cells = self.footprint(&s.machine);
                let x = home[0] + edge(&cells, 0, step) + step;
                ([x, home[1], home[2]], s.feed, west)
            })
            .collect()
    }

    /// 摆管前给支线上游的机器贴泵件。
    pub(super) fn side_tap(
        &mut self,
        plan: &Layout,
        at: BlockPos,
        d: [i32; 3],
    ) -> Result<(), Stuck> {
        let &(_, outlet, west) = plan
            .taps
            .iter()
            .find(|t| t.0 == d)
            .ok_or("找不到支线泵件")?;
        let (dx, face) = if west { (1, 1) } else { (-1, 0) };
        self.sneaking = true;
        let done = self.pump_cover(at.offset([dx, 0, 0]), face, false, outlet);
        self.sneaking = false;
        done
    }
}
