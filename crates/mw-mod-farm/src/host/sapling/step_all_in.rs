//! 从 `sapling` 拆出：`step_all_in`、`compost`。

use super::*;

impl Saplings {
    /// 推进所有已加载且满足 `active` 的树苗，返回到期成树的 `(坐标, 种植时刻)` 列表。
    pub fn step_all_in(
        &mut self,
        now: u64,
        seed: i64,
        grid: &dyn Grid,
        active: impl Fn(BlockPos) -> bool,
        wet_at: impl Fn(BlockPos) -> bool,
    ) -> Vec<(BlockPos, u64)> {
        let mut due = Vec::new();
        let mut finished = Vec::new();
        for (&pos, state) in &mut self.0 {
            if !active(pos) || grid.chunk(pos.chunk()).is_none() {
                continue;
            }
            if !has_growth_light(grid, pos) {
                state.blocked = Some(PlantBlock::Dark);
                continue;
            }
            let wet = wet_at(pos);
            if state.blocked == Some(PlantBlock::Dark) {
                state.blocked = None;
                if state.due_ms <= now {
                    let dur = stage_duration(seed, pos, state.stage, now, wet);
                    state.due_ms = now.saturating_add(dur);
                }
            }
            while state.due_ms <= now {
                state.blocked = None;
                if state.stage + 1 >= SAPLING_STAGES {
                    due.push((pos, state.planted_ms));
                    finished.push(pos);
                    break;
                }
                let at = state.due_ms;
                state.stage += 1;
                let dur = stage_duration(seed, pos, state.stage, at, wet);
                match at.checked_add(dur) {
                    Some(next) => state.due_ms = next,
                    None => {
                        state.due_ms = u64::MAX;
                        break;
                    }
                }
            }
        }
        for pos in finished {
            self.0.remove(&pos);
        }
        due
    }

    /// 对树苗施用堆肥催熟：60% 立刻推进 1 阶段，40% 剩余时间减半（至少减 20 秒，夹紧到 `now`）。
    pub fn compost(&mut self, pos: BlockPos, now: u64, seed: i64) -> CompostResult {
        let Some(state) = self.0.get_mut(&pos) else {
            return CompostResult::NotApplicable;
        };
        if state.blocked == Some(PlantBlock::Dark) {
            return CompostResult::NotApplicable;
        }
        let advance = roll_chance(
            seed as u64,
            pos_subject(pos.x, pos.y, pos.z),
            now,
            PURPOSE_COMPOST_BOOST,
            600,
        );
        if advance {
            state.blocked = None;
            if state.stage + 1 >= SAPLING_STAGES {
                state.due_ms = now;
            } else {
                state.stage += 1;
                let dur = stage_duration(seed, pos, state.stage, now, false);
                state.due_ms = now.saturating_add(dur);
            }
            CompostResult::AdvancedStage
        } else {
            let rem = state.due_ms.saturating_sub(now);
            if rem == 0 {
                return CompostResult::NotApplicable;
            }
            let cut = rem.div_ceil(2).max(20_000).min(rem);
            state.due_ms = state.due_ms.saturating_sub(cut).max(now);
            CompostResult::Shortened(cut)
        }
    }
}
