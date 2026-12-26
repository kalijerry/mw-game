//! 区块拉取背压与退避：对连续服务端忙的区块指数退避，并按批次忙比例自适应调节并发批数。

use super::queue::BATCHES;
use super::Ask;
use crate::worker::chunks::CooldownKind;
use mw_world::ChunkPos;
use std::collections::HashMap;
use std::time::Duration;

const MIN_BATCHES: usize = 1;
const CLEAN_STEP: u8 = 2;
const NEAR_BUSY_CAP: Duration = Duration::from_millis(500);
const MAX_BUSY_WAIT: Duration = Duration::from_secs(4);
const MAX_STREAKS: usize = 4096;

/// 记录并发批次上限与逐块 `Busy` 连击次数，防止大视距下固定 250ms 重试形成风暴。
pub(super) struct Pacing {
    max_batches: usize,
    clean_batches: u8,
    busy_streaks: HashMap<ChunkPos, u8>,
}

impl Default for Pacing {
    fn default() -> Self {
        Self {
            max_batches: BATCHES,
            clean_batches: 0,
            busy_streaks: HashMap::new(),
        }
    }
}

impl Pacing {
    pub(super) fn max_batches(&self) -> usize {
        self.max_batches
    }

    pub(super) fn handle(&mut self, ask: &Ask) {
        match ask {
            Ask::Clear | Ask::Spawn { .. } => *self = Self::default(),
            Ask::Forget(positions) => {
                for pos in positions {
                    self.busy_streaks.remove(pos);
                }
            }
            Ask::Urgent(pos) => {
                self.busy_streaks.remove(pos);
            }
            _ => {}
        }
    }

    /// 按区块连续 `Busy` 次数计算指数退避冷却；身边区块上限更短以保障脚下先就绪。
    pub(super) fn on_result(
        &mut self,
        pos: ChunkPos,
        failed: Option<(Duration, CooldownKind)>,
        near: bool,
    ) -> Option<(Duration, CooldownKind)> {
        let Some((base, CooldownKind::Busy)) = failed else {
            self.busy_streaks.remove(&pos);
            return failed;
        };
        if self.busy_streaks.len() >= MAX_STREAKS && !self.busy_streaks.contains_key(&pos) {
            self.busy_streaks.clear();
        }
        let streak = self.busy_streaks.entry(pos).or_insert(0);
        let shift = u32::from((*streak).min(4));
        *streak = streak.saturating_add(1);
        let cap = if near { NEAR_BUSY_CAP } else { MAX_BUSY_WAIT };
        let wait = base.saturating_mul(1u32 << shift).min(cap);
        Some((wait, CooldownKind::Busy))
    }

    /// AIMD 调整并发批数：单批 >=25% 忙则减半，连续 `CLEAN_STEP` 批无忙则加 1。
    pub(super) fn observe_batch(&mut self, total: usize, busy: usize) {
        if total == 0 {
            return;
        }
        if busy > 0 && busy.saturating_mul(4) >= total {
            self.max_batches = (self.max_batches / 2).max(MIN_BATCHES);
            self.clean_batches = 0;
        } else if busy == 0 {
            self.clean_batches = self.clean_batches.saturating_add(1);
            if self.clean_batches >= CLEAN_STEP {
                self.clean_batches = 0;
                self.max_batches = (self.max_batches + 1).min(BATCHES);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_chunk_busy_backs_off_exponentially_and_resets_on_recovery_or_ask() {
        let mut p = Pacing::default();
        let pos = ChunkPos::new(20, 0, 20);
        let busy = Some((Duration::from_millis(250), CooldownKind::Busy));
        let got: Vec<_> = (0..6)
            .map(|_| p.on_result(pos, busy, false).unwrap().0)
            .collect();
        assert_eq!(
            got,
            vec![
                Duration::from_millis(250),
                Duration::from_millis(500),
                Duration::from_secs(1),
                Duration::from_secs(2),
                Duration::from_secs(4),
                Duration::from_secs(4),
            ]
        );

        p.on_result(pos, None, false);
        assert_eq!(
            p.on_result(pos, busy, false).unwrap().0,
            Duration::from_millis(250)
        );
        p.handle(&Ask::Forget(vec![pos]));
        assert_eq!(
            p.on_result(pos, busy, false).unwrap().0,
            Duration::from_millis(250)
        );
        p.handle(&Ask::Urgent(pos));
        assert_eq!(
            p.on_result(pos, busy, false).unwrap().0,
            Duration::from_millis(250)
        );
        p.handle(&Ask::Spawn {
            at: ChunkPos::new(0, 0, 0),
            serial: 2,
        });
        assert_eq!(
            p.on_result(pos, busy, false).unwrap().0,
            Duration::from_millis(250)
        );
        p.handle(&Ask::Clear);
        assert_eq!(
            p.on_result(pos, busy, false).unwrap().0,
            Duration::from_millis(250)
        );
    }

    #[test]
    fn near_chunk_busy_backoff_caps_at_500ms() {
        let mut p = Pacing::default();
        let pos = ChunkPos::new(1, 0, 1);
        let busy = Some((Duration::from_millis(250), CooldownKind::Busy));
        let got: Vec<_> = (0..3)
            .map(|_| p.on_result(pos, busy, true).unwrap().0)
            .collect();
        assert_eq!(
            got,
            vec![
                Duration::from_millis(250),
                Duration::from_millis(500),
                Duration::from_millis(500),
            ]
        );
    }

    #[test]
    fn aimd_batch_cap_halves_on_busy_ignores_light_noise_and_recovers() {
        let mut p = Pacing::default();
        assert_eq!(p.max_batches(), BATCHES);

        p.observe_batch(10, 2); // 20% < 25%，忽略轻微抖动。
        assert_eq!(p.max_batches(), BATCHES);

        p.observe_batch(8, 2); // 25% -> 4/2 = 2。
        assert_eq!(p.max_batches(), 2);
        p.observe_batch(8, 3); // >=25% -> 2/2 = 1。
        assert_eq!(p.max_batches(), 1);
        p.observe_batch(8, 8);
        assert_eq!(p.max_batches(), 1);

        p.observe_batch(8, 0);
        assert_eq!(p.max_batches(), 1);
        p.observe_batch(8, 0);
        assert_eq!(p.max_batches(), 2);
        p.observe_batch(8, 0);
        p.observe_batch(8, 0);
        assert_eq!(p.max_batches(), 3);
        p.observe_batch(8, 0);
        p.observe_batch(8, 0);
        assert_eq!(p.max_batches(), BATCHES);

        p.observe_batch(8, 4);
        assert_eq!(p.max_batches(), 2);
        p.handle(&Ask::Spawn {
            at: ChunkPos::new(0, 0, 0),
            serial: 3,
        });
        assert_eq!(p.max_batches(), BATCHES);
        p.observe_batch(8, 4);
        assert_eq!(p.max_batches(), 2);
        p.handle(&Ask::Clear);
        assert_eq!(p.max_batches(), BATCHES);
    }
}
