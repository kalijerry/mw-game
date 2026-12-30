//! 物理域状态上的随机刻与堆肥桶接口，拆自 `state` 以控制单文件行数。

use crate::cells::{Cells, PhysicsRead, Pos};
use crate::composter::ComposterMap;
use crate::PhysicsState;

impl PhysicsState {
    /// 设置随机刻速率（`randomTickSpeed`，夹紧到 `0..=MAX_RANDOM_TICK_SPEED`）。
    pub fn set_random_tick_speed(&mut self, speed: u32) {
        self.random.set_speed(speed);
    }

    /// 当前随机刻速率（`randomTickSpeed`）。
    pub fn random_tick_speed(&self) -> u32 {
        self.random.speed()
    }

    /// 设置随机刻世界种子。
    pub fn set_random_seed(&mut self, seed: u64) {
        self.random.set_seed(seed);
    }

    /// 已推进的随机刻步数。
    pub fn random_steps(&self) -> u64 {
        self.random.steps()
    }

    /// 读取指定坐标的堆肥桶层数（`0..=8`）。
    pub fn composter_level(&self, pos: Pos) -> u8 {
        self.composters.level(pos)
    }

    /// 读取指定坐标的堆肥桶比较器模拟信号强度（`0..=8`）。
    pub fn composter_signal(&self, pos: Pos) -> u8 {
        self.composters.signal(pos)
    }

    /// 可写访问堆肥桶状态表。
    pub fn composters_mut(&mut self) -> &mut ComposterMap {
        &mut self.composters
    }

    /// 只读访问堆肥桶状态表。
    pub fn composters(&self) -> &ComposterMap {
        &self.composters
    }

    /// 推进确定性随机刻至 `until_ms`，仅采样 `loaded_chunks` 中属于 `active_chunks` 的区块。
    ///
    /// `skip_managed` 为真时跳过由 `farm` 可选包托管的耕地作物与树苗。
    /// 返回本次拟议的格子变化（按位置升序）。
    pub fn advance_random_ticks(
        &mut self,
        view: &dyn PhysicsRead,
        until_ms: u64,
        active_chunks: Option<&std::collections::BTreeSet<Pos>>,
        loaded_chunks: &[Pos],
        skip_managed: bool,
    ) -> Vec<(Pos, mw_world::BlockId)> {
        let mut cells = Cells::new(view);
        let ran = crate::random_tick::run_random_ticks(
            &mut self.random,
            &mut cells,
            until_ms,
            active_chunks,
            loaded_chunks,
            |cells, pos, seed, step| {
                crate::growth::random_tick_cell(cells, pos, seed, step, skip_managed);
            },
        );
        if ran > 0 {
            self.composters.settle_full(active_chunks);
        }
        cells.into_sets()
    }
}
