//! 上行挖掘进度上报节奏控制：变化即发、持续挖掘定期续期、停挖有限次退避重发至确认。
use super::presence::Lease;
use super::{Duration, Instant};
use mw_network::authority::DigMark;

/// 持续挖掘同一阶段时刷新服务端的间隔（远小于服务端 1500ms 过期时间）。
const DIG_REFRESH: Duration = Duration::from_millis(400);
/// 停挖包未获确认前的最小重发间隔，避免高 RTT 下每 tick 紧循环发包。
const STOP_RETRY: Duration = Duration::from_millis(200);
/// 停挖包最多发送次数（超出后由服务端 1500ms 超时兜底清除）。
const MAX_STOP_RETRIES: u8 = 3;

#[derive(Default)]
pub(super) struct DigReporter {
    lease: Lease,
    last_sent: Option<Option<DigMark>>,
    last_at: Option<Instant>,
    stop_seq: Option<u64>,
    stop_retries: u8,
    acked_seq: u64,
}

impl DigReporter {
    /// 若本次需要立即随路径带上 `0xA4` 挖掘扩展段，返回 `Some(update)`；否则返回 `None`。
    pub(super) fn pending(
        &mut self,
        lease: Lease,
        current: Option<DigMark>,
        now: Instant,
    ) -> Option<Option<Option<DigMark>>> {
        if lease != self.lease {
            self.lease = lease;
            self.last_sent = None;
            self.last_at = None;
            self.stop_seq = None;
            self.stop_retries = 0;
            self.acked_seq = 0;
        }
        match current {
            Some(mark) => {
                let changed = self.last_sent != Some(Some(mark));
                let stale = self
                    .last_at
                    .is_none_or(|t| now.saturating_duration_since(t) >= DIG_REFRESH);
                (changed || stale).then_some(Some(Some(mark)))
            }
            None => {
                let was_digging = matches!(self.last_sent, Some(Some(_)));
                if was_digging {
                    return Some(Some(None));
                }
                let unacked_stop = self.stop_seq.is_some_and(|s| self.acked_seq < s);
                let cooled = self
                    .last_at
                    .is_none_or(|t| now.saturating_duration_since(t) >= STOP_RETRY);
                (unacked_stop && cooled && self.stop_retries < MAX_STOP_RETRIES)
                    .then_some(Some(None))
            }
        }
    }

    pub(super) fn note_sent(&mut self, seq: u64, update: Option<Option<DigMark>>, now: Instant) {
        let Some(next) = update else { return };
        self.last_sent = Some(next);
        self.last_at = Some(now);
        match next {
            Some(_) => {
                self.stop_seq = None;
                self.stop_retries = 0;
            }
            None => {
                // 锁定首次停挖序号，防止重发不断后移确认目标导致无法收敛。
                self.stop_seq.get_or_insert(seq);
                self.stop_retries = self.stop_retries.saturating_add(1);
            }
        }
    }

    pub(super) fn confirm(&mut self, seq: u64) {
        self.acked_seq = self.acked_seq.max(seq);
        if self.stop_seq.is_some_and(|s| self.acked_seq >= s) {
            self.stop_seq = None;
            self.stop_retries = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_lease() -> Lease {
        Lease { id: 1, serial: 1 }
    }

    fn sample_mark(stage: u8) -> DigMark {
        DigMark {
            space: None,
            cell: [1, 2, 3],
            stage,
        }
    }

    #[test]
    fn stop_retries_pin_first_seq_and_converge_on_ack() {
        let mut r = DigReporter::default();
        let lease = sample_lease();
        let t0 = Instant::now();
        let start = r.pending(lease, Some(sample_mark(1)), t0).flatten();
        assert_eq!(start, Some(Some(sample_mark(1))));
        r.note_sent(1, start, t0);

        // 停挖立刻发一次（seq = 2），记录确认目标为 2。
        let t1 = t0 + Duration::from_millis(70);
        let stop1 = r.pending(lease, None, t1).flatten();
        assert_eq!(stop1, Some(None));
        r.note_sent(2, stop1, t1);
        assert_eq!(r.stop_seq, Some(2));

        // 退避窗口内不重复发送。
        let t2 = t1 + Duration::from_millis(70);
        assert_eq!(r.pending(lease, None, t2), None);

        // 超过退避窗口后重发（seq = 3），但确认目标仍锁定为 2。
        let t3 = t1 + STOP_RETRY;
        let stop2 = r.pending(lease, None, t3).flatten();
        assert_eq!(stop2, Some(None));
        r.note_sent(3, stop2, t3);
        assert_eq!(r.stop_seq, Some(2));

        // 收到旧帧 seq = 2 的确认后立即收敛停止重发。
        r.confirm(2);
        assert_eq!(r.stop_seq, None);
        assert_eq!(r.pending(lease, None, t3 + STOP_RETRY * 2), None);
    }

    #[test]
    fn stop_retries_are_capped_even_without_ack() {
        let mut r = DigReporter::default();
        let lease = sample_lease();
        let mut now = Instant::now();
        let start = r.pending(lease, Some(sample_mark(3)), now).flatten();
        r.note_sent(1, start, now);

        let mut stops = 0u8;
        for seq in 2..=10 {
            now += STOP_RETRY;
            if let Some(upd) = r.pending(lease, None, now) {
                r.note_sent(seq, upd, now);
                stops += 1;
            }
        }
        assert_eq!(stops, MAX_STOP_RETRIES);
    }
}
