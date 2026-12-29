//! 环境域对雷暴落雷、降水判断与 `doFireTick` 规则开关的辅助接线。
//!
//! 均属运行期规则钩子与只读派生查询，不改变 `base:environment` v1 存档字节。

use crate::EnvironmentState;
use mw_world::{
    thunder_steps, thunder_strike, BlockAccess, BlockRegistry, ChunkPos, LightningStrike,
    ThunderCtx,
};

impl EnvironmentState {
    /// 当前是否处于雷暴天气（如 `base:thunder`）。
    pub fn is_thundering(&self) -> bool {
        self.env.view(&self.weather).thunder
    }

    /// 当前是否正在降水（降雨或降雪）。
    pub fn is_precipitating(&self) -> bool {
        self.env.view(&self.weather).precipitation > 0
    }

    /// 设置 `doFireTick` 火焰推进门控（默认开启）。
    pub fn set_do_fire_tick(&mut self, enabled: bool) {
        self.fire_disabled = !enabled;
    }

    /// 查询当前 `doFireTick` 是否开启。
    pub fn do_fire_tick(&self) -> bool {
        !self.fire_disabled
    }

    /// 按世界种子与当前雷暴天气，计算 `from_ms..=to_ms` 区间内的确定性落雷事件。
    pub fn thunder_strikes_between(
        &self,
        world: &dyn BlockAccess,
        reg: &dyn BlockRegistry,
        from_ms: u64,
        to_ms: u64,
        chunks: &[ChunkPos],
        chance_den: u64,
    ) -> Vec<LightningStrike> {
        if !self.is_thundering() || chunks.is_empty() {
            return Vec::new();
        }
        let ctx = ThunderCtx {
            thunder: true,
            do_fire_tick: self.do_fire_tick(),
            chance_den,
        };
        thunder_steps(from_ms, to_ms)
            .filter_map(|step| thunder_strike(world, reg, self.seed, step, chunks, ctx))
            .collect()
    }
}
