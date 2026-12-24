//! 上行挖掘进度上报节奏控制：变化即发、持续挖掘定期续期、停挖重发至确认。
use super::presence::Lease;
use super::{Duration, Instant};
use mw_network::authority::DigMark;

/// 持续挖掘同一阶段时刷新服务端的间隔（远小于服务端 1500ms 过期时间）。
const DIG_REFRESH: Duration = Duration::from_millis(400);

#[derive(Default)]
pub(super) struct DigReporter {
    lease: Lease,
    last_sent: Option<Option<DigMark>>,
    last_at: Option<Instant>,
    stop_seq: Option<u64>,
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
                let unacked_stop = self.stop_seq.is_some_and(|s| self.acked_seq < s);
                (was_digging || unacked_stop).then_some(Some(None))
            }
        }
    }

    pub(super) fn note_sent(&mut self, seq: u64, update: Option<Option<DigMark>>, now: Instant) {
        let Some(next) = update else { return };
        self.last_sent = Some(next);
        self.last_at = Some(now);
        match next {
            Some(_) => self.stop_seq = None,
            None => self.stop_seq = Some(seq),
        }
    }

    pub(super) fn confirm(&mut self, seq: u64) {
        self.acked_seq = self.acked_seq.max(seq);
    }
}
