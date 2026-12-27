//! 星际微粒收集器：没有配方，摆下、通上电就按时间产微粒，隔一阵来取。

use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::endgame::{PARTICLE_COLLECTOR, STELLAR_PARTICLE};
use crate::know::{How, Way};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 出一份微粒要的游戏时间，秒。和收集器的规则一致。
const SECS: f64 = 300.0;

/// 登记“用收集器出微粒”这条做法。
pub(crate) fn ways(ways: &mut BTreeMap<String, Vec<Way>>) {
    ways.entry(STELLAR_PARTICLE.into()).or_default().push(Way {
        how: How::Machine(PARTICLE_COLLECTOR.into(), "collect".into()),
        inputs: Vec::new(),
        out: 1,
        secs: SECS,
    });
}

impl Bot {
    /// 守着收集器攒够 `lots` 份微粒再取回来。
    pub(crate) fn gather_particles(&mut self, lots: u32, depth: u32) -> Result<(), Stuck> {
        let at = self.powered(PARTICLE_COLLECTOR, depth)?;
        self.ensure_rig_modules(PARTICLE_COLLECTOR, at, depth)?;
        self.await_particles(at, lots)
    }

    /// 在通着电的收集器旁等够 `lots` 份，取回背包。
    pub(crate) fn await_particles(&mut self, at: BlockPos, lots: u32) -> Result<(), Stuck> {
        let was = std::mem::replace(&mut self.diary.doing, Doing::Wait);
        // 多给一倍时间：电网不够时产得慢。
        let limit = SECS as f32 * lots as f32 * 2.0;
        let mut spent = 0.0;
        let mut made = 0;
        while made < lots && spent < limit && !self.late() {
            self.wait(30.0);
            spent += 30.0;
            let out = self.window(at).map_or_else(Vec::new, |w| w.outputs);
            made = out
                .iter()
                .filter(|(k, _)| k == STELLAR_PARTICLE)
                .map(|(_, n)| *n)
                .sum();
        }
        self.diary.doing = was;
        self.collect(at)?;
        if made < lots {
            return Err(format!("收集器 {spent:.0} 秒只出了 {made} 份微粒"));
        }
        Ok(())
    }
}
