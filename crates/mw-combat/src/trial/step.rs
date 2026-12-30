//! 试炼状态机按精确时间戳推进、首领阶段转换、撤离失败回退与首次通关结算。

use super::{
    FailReason, SpawnOrder, Trial, TrialEvent, TrialPhase, TrialReward, CLEAR_REWARD,
    DEFAULT_WAVES, FIRST_CLEAR_BONUS, TRIAL_LEAVE_GRACE_MS,
};

impl Trial {
    /// 处理试炼实体移除：首领被移除时判定胜利，波次清场时立即推进下一波。
    pub fn on_entity_removed(&mut self, seed: u64, id: u64, now_ms: u64) -> Vec<TrialEvent> {
        if !self.entities.remove(&id) {
            return Vec::new();
        }
        let mut out = Vec::new();
        if let TrialPhase::Boss {
            run_id, boss_id, ..
        } = self.phase
        {
            if id == boss_id {
                self.finish_victory(run_id, now_ms, &mut out);
                return out;
            }
        }
        if let TrialPhase::Wave { .. } = self.phase {
            if self.entities.is_empty() {
                self.step_wave_boundary(seed, now_ms, &mut out);
            }
        }
        out
    }

    /// 根据首领当前生命值推进阶段（1–3）并在阶段切换时生成护卫刷怪指令。
    pub fn on_boss_hp(
        &mut self,
        seed: u64,
        boss_id: u64,
        hp: u32,
        max_hp: u32,
        now_ms: u64,
    ) -> Vec<TrialEvent> {
        let mut out = Vec::new();
        if max_hp == 0 {
            return out;
        }
        let (run_id, prev, next_phase) = match &mut self.phase {
            TrialPhase::Boss {
                run_id,
                boss_id: active,
                phase,
                ..
            } if *active == boss_id => {
                let target = if u64::from(hp) * 3 <= u64::from(max_hp) {
                    3
                } else if u64::from(hp) * 3 <= u64::from(max_hp) * 2 {
                    2
                } else {
                    1
                };
                if target <= *phase {
                    return out;
                }
                let old = *phase;
                *phase = target;
                (*run_id, old, target)
            }
            _ => return out,
        };
        for p in (prev + 1)..=next_phase {
            out.push(TrialEvent::BossPhaseChanged {
                run_id,
                boss_id,
                phase: p,
                at_ms: now_ms,
            });
            let slot_base = 100 + u32::from(p) * 10;
            let escorts = if p == 2 { 1 } else { 2 };
            for i in 0..escorts {
                let eid = self.alloc_id();
                let pos = self.ring_pos(seed, run_id, 99, slot_base + i);
                out.push(TrialEvent::SpawnRequested(SpawnOrder {
                    entity_id: eid,
                    wave: 99,
                    kind: "base:mob_slinger".to_owned(),
                    pos,
                    base_hp: 10,
                    is_boss: false,
                    affixes: Vec::new(),
                }));
            }
        }
        out
    }

    /// 以指定原因中止当前活跃试炼并输出待清理实体编号。
    pub fn fail(&mut self, reason: FailReason, now_ms: u64) -> Option<TrialEvent> {
        let run_id = match self.phase {
            TrialPhase::Prep { run_id, .. }
            | TrialPhase::Wave { run_id, .. }
            | TrialPhase::Boss { run_id, .. } => run_id,
            TrialPhase::Idle | TrialPhase::Victory { .. } | TrialPhase::Failed { .. } => {
                return None;
            }
        };
        let cleanup_ids: Vec<u64> = std::mem::take(&mut self.entities).into_iter().collect();
        self.absent_since_ms = None;
        self.participants = 0;
        self.phase = TrialPhase::Failed {
            run_id,
            at_ms: now_ms,
            reason,
        };
        Some(TrialEvent::Failed {
            run_id,
            reason,
            at_ms: now_ms,
            cleanup_ids,
        })
    }

    /// 将试炼状态机按精确时间戳推进至 `now_ms` 并返回触发的事件列表。
    pub fn advance(&mut self, seed: u64, now_ms: u64) -> Vec<TrialEvent> {
        let mut out = Vec::new();
        while self.is_active() {
            if let Some(since) = self.absent_since_ms {
                let abort_at = since.saturating_add(TRIAL_LEAVE_GRACE_MS);
                let phase_at = match self.phase {
                    TrialPhase::Prep { next_at_ms, .. } | TrialPhase::Wave { next_at_ms, .. } => {
                        next_at_ms
                    }
                    TrialPhase::Boss { enrage_at_ms, .. } => enrage_at_ms,
                    _ => u64::MAX,
                };
                if abort_at <= now_ms && abort_at <= phase_at {
                    if let Some(ev) = self.fail(FailReason::Retreated, abort_at) {
                        out.push(ev);
                    }
                    break;
                }
            }
            match self.phase {
                TrialPhase::Prep { run_id, next_at_ms } if next_at_ms <= now_ms => {
                    self.start_wave(seed, run_id, 1, next_at_ms, &mut out);
                }
                TrialPhase::Wave { next_at_ms, .. } if next_at_ms <= now_ms => {
                    self.step_wave_boundary(seed, next_at_ms, &mut out);
                }
                TrialPhase::Boss { enrage_at_ms, .. } if enrage_at_ms <= now_ms => {
                    if let Some(ev) = self.fail(FailReason::TimedOut, enrage_at_ms) {
                        out.push(ev);
                    }
                    break;
                }
                _ => break,
            }
        }
        out
    }

    fn start_wave(
        &mut self,
        seed: u64,
        run_id: u64,
        wave: u32,
        at_ms: u64,
        out: &mut Vec<TrialEvent>,
    ) {
        let total = DEFAULT_WAVES.len() as u32;
        let next_at_ms = at_ms.saturating_add(DEFAULT_WAVES[(wave - 1) as usize].duration_ms);
        self.phase = TrialPhase::Wave {
            run_id,
            index: wave,
            total,
            next_at_ms,
        };
        out.push(TrialEvent::WaveStarted {
            run_id,
            wave,
            total,
            at_ms,
        });
        for order in self.spawn_wave(seed, run_id, wave) {
            out.push(TrialEvent::SpawnRequested(order));
        }
    }

    fn step_wave_boundary(&mut self, seed: u64, at_ms: u64, out: &mut Vec<TrialEvent>) {
        let (run_id, index, total) = match self.phase {
            TrialPhase::Wave {
                run_id,
                index,
                total,
                ..
            } => (run_id, index, total),
            _ => return,
        };
        if index < total {
            self.start_wave(seed, run_id, index + 1, at_ms, out);
        } else {
            let (_, _, order) = self.spawn_boss(seed, run_id, at_ms);
            out.push(TrialEvent::SpawnRequested(order));
        }
    }

    fn finish_victory(&mut self, run_id: u64, at_ms: u64, out: &mut Vec<TrialEvent>) {
        let first_clear = !self.first_clear_done;
        if first_clear {
            self.first_clear_done = true;
            self.first_clear_run_id = Some(run_id);
        }
        let cleanup_ids: Vec<u64> = std::mem::take(&mut self.entities).into_iter().collect();
        self.absent_since_ms = None;
        self.phase = TrialPhase::Victory {
            run_id,
            at_ms,
            first_clear,
        };
        self.rewards.entry(run_id).or_insert_with(|| {
            let mut items: Vec<(String, u32)> = CLEAR_REWARD
                .iter()
                .map(|&(id, qty)| (id.to_owned(), qty))
                .collect();
            if first_clear {
                items.extend(
                    FIRST_CLEAR_BONUS
                        .iter()
                        .map(|&(id, qty)| (id.to_owned(), qty)),
                );
            }
            TrialReward {
                run_id,
                first_clear,
                items,
                claimed: false,
            }
        });
        out.push(TrialEvent::Cleared {
            run_id,
            first_clear,
            at_ms,
            cleanup_ids,
        });
    }
}
