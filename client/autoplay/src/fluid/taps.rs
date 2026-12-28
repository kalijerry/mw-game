//! 支线内部要从第二个输出罐接的管：找出是哪几节。

use super::layout::Layout;
use super::Plan;
use crate::bot::{Bot, Stuck};
use mw_world::BlockPos;

const EAST_FACE: u8 = 0;

impl Bot {
    /// 版面里主格的顺序是支线在前，和这里一致。返回管的位置和罐号。
    pub(super) fn taps(&self, line: &Plan, plan: &Layout) -> Vec<([i32; 3], u8)> {
        let stages = line.sides.iter().flat_map(|s| &s.stages);
        stages
            .zip(&plan.homes)
            .filter(|(s, _)| s.feed > 1)
            .map(|(s, home)| {
                // 紧挨机器东面的那一格。
                let cells = self.footprint(&s.machine);
                let east = cells.iter().map(|c| c[0]).max().unwrap_or(0) + 1;
                ([home[0] + east, home[1], home[2]], s.feed)
            })
            .collect()
    }

    /// 摆支线里要抽第二个罐的那节管之前，在它西边机器的东面贴泵件。
    pub(super) fn side_tap(
        &mut self,
        plan: &Layout,
        at: BlockPos,
        d: [i32; 3],
    ) -> Result<(), Stuck> {
        let outlet = plan.taps.iter().find(|t| t.0 == d).map_or(1, |t| t.1);
        self.sneaking = true;
        let done = self.pump_cover(at.offset([-1, 0, 0]), EAST_FACE, false, outlet);
        self.sneaking = false;
        done
    }
}
