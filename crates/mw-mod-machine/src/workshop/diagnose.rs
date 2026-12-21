//! 停工诊断：界面、世界提示和服务端查询共用的入口。

use super::Workshop;
use mw_machine::Diagnosis;
use mw_world::BlockPos;

impl Workshop {
    /// 该位置机器的停工诊断；没有机器为 `None`。
    pub fn diagnose(&self, pos: BlockPos) -> Option<Diagnosis> {
        self.read_machine(pos, |m| m.diagnose(self.choices.candidates(m)))
    }

    /// `center` 水平 `radius`、竖直一半距离内没在生产的机器，按坐标排序。
    pub fn stalls_near(&self, center: BlockPos, radius: i32) -> Vec<(BlockPos, Diagnosis)> {
        let near = |p: &BlockPos| {
            p.x.abs_diff(center.x).max(p.z.abs_diff(center.z)) <= radius.unsigned_abs()
                && p.y.abs_diff(center.y) <= radius.unsigned_abs() / 2
        };
        self.factory
            .machines
            .positions()
            .into_iter()
            .filter(near)
            .filter_map(|p| Some((p, self.diagnose(p)?)))
            .filter(|(_, d)| *d != Diagnosis::Running)
            .collect()
    }
}
