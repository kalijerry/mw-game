//! 星际微粒收集器：没有配方，摆下、通上电就按时间产微粒，隔一阵来取。

use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::endgame::{PARTICLE_COLLECTOR, STELLAR_PARTICLE};
use crate::know::{How, Way};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 出一份微粒要的游戏时间，秒。和收集器的规则一致。
const SECS: f64 = 300.0;

/// 登记“用收集器出微粒”及终局熔炼炉（催化熔炉/熔星炉）的来源做法。
pub(crate) fn ways(ways: &mut BTreeMap<String, Vec<Way>>) {
    ways.entry(STELLAR_PARTICLE.into()).or_default().push(Way {
        how: How::Machine(PARTICLE_COLLECTOR.into(), "collect".into()),
        inputs: Vec::new(),
        out: 1,
        secs: SECS,
    });
    // 并行任务占用 know.rs，先由此处统一挂接终局催化熔炉与熔星炉来源。
    crate::endgame::star_smelter::ways(ways);
}

impl Bot {
    /// 守着收集器攒够 `lots` 份微粒再取回来。
    /// `crates/mw-factory-host/src/rigs.rs` 未将收集器列为大机器配套工位，无需控制柜/配电柜。
    pub(crate) fn gather_particles(&mut self, lots: u32, depth: u32) -> Result<(), Stuck> {
        let at = self.powered(PARTICLE_COLLECTOR, depth)?;
        self.wait_particles(at, lots, Some(depth))
    }

    /// 在通着电的收集器旁等够 `lots` 份，取回背包。
    pub(crate) fn await_particles(&mut self, at: BlockPos, lots: u32) -> Result<(), Stuck> {
        self.wait_particles(at, lots, None)
    }

    fn wait_particles(
        &mut self,
        at: BlockPos,
        lots: u32,
        stoke_depth: Option<u32>,
    ) -> Result<(), Stuck> {
        let was = std::mem::replace(&mut self.diary.doing, Doing::Wait);
        // 多给一倍时间：电网不够时产得慢。
        let limit = SECS as f32 * lots as f32 * 2.0;
        let mut spent = 0.0;
        let mut made = 0;
        let mut stoke_err = None;
        while made < lots && spent < limit && !self.late() {
            if let Some(depth) = stoke_depth {
                if !self.grid(at).1.is_empty() {
                    if let Err(e) = self.stoke(at, depth) {
                        stoke_err = Some(e);
                        break;
                    }
                }
            }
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
        if let Some(e) = stoke_err {
            return Err(e);
        }
        self.collect(at)?;
        if made < lots {
            return Err(format!("收集器 {spent:.0} 秒只出了 {made} 份微粒"));
        }
        Ok(())
    }
}
