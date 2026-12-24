//! 从 `wild_plant` 拆出：`view`、`due_positions`、`take_due` 等。

use super::*;

impl WildPlants {
    /// 查询指定位置的自然植物状态。
    pub fn view(&self, pos: BlockPos) -> Option<WildPlantState> {
        self.0.get(&pos).copied()
    }

    /// 列出已到期且所在区块已读入的根部位置，不移出集合。
    pub fn due_positions(&self, now: u64, loaded: impl Fn(BlockPos) -> bool) -> Vec<BlockPos> {
        self.0
            .iter()
            .filter(|(&pos, state)| state.due_ms <= now && loaded(pos))
            .map(|(&pos, _)| pos)
            .collect()
    }

    /// 取出并移出已到期且所在区块已读入的自然植物。
    pub fn take_due(
        &mut self,
        now: u64,
        loaded: impl Fn(BlockPos) -> bool,
    ) -> Vec<(BlockPos, WildPlantState)> {
        let keys = self.due_positions(now, loaded);
        keys.into_iter()
            .filter_map(|pos| self.0.remove(&pos).map(|state| (pos, state)))
            .collect()
    }

    /// 生长一节后重新安排下一节的到期时间。
    pub fn reschedule_after_growth(
        &mut self,
        pos: BlockPos,
        now: u64,
        seed: i64,
        mut state: WildPlantState,
    ) {
        state.blocked = None;
        state.due_ms = now.saturating_add(next_duration(state.kind, seed, pos, now));
        self.0.insert(pos, state);
    }

    /// 受阻时记录原因并按短间隔重试。
    pub fn mark_blocked(
        &mut self,
        pos: BlockPos,
        now: u64,
        seed: i64,
        mut state: WildPlantState,
        reason: PlantBlock,
    ) {
        let retry = jittered_duration(
            WILD_RETRY_MS,
            seed as u64,
            pos_subject(pos.x, pos.y, pos.z),
            now,
            PURPOSE_WILD_PACING,
            80,
            120,
        );
        state.blocked = Some(reason);
        state.due_ms = now.saturating_add(retry);
        self.0.insert(pos, state);
    }

    /// 对自然植物施用堆肥催熟：60% 立刻到期，40% 剩余时间减半。
    pub fn compost(&mut self, pos: BlockPos, now: u64, seed: i64) -> CompostResult {
        let Some(state) = self.0.get_mut(&pos) else {
            return CompostResult::NotApplicable;
        };
        let advance = roll_chance(
            seed as u64,
            pos_subject(pos.x, pos.y, pos.z),
            now,
            PURPOSE_COMPOST_BOOST,
            600,
        );
        if advance {
            state.blocked = None;
            state.due_ms = now;
            CompostResult::AdvancedStage
        } else {
            let rem = state.due_ms.saturating_sub(now);
            if rem == 0 {
                return CompostResult::NotApplicable;
            }
            let cut = rem.div_ceil(2);
            state.due_ms = state.due_ms.saturating_sub(cut).max(now);
            CompostResult::Shortened(cut)
        }
    }
}
