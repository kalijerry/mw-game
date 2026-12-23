//! QUIC 路径存活判定：只有状态与计时，不碰网络。
//!
//! 只有收到新的双向探测应答（而不只是旧包的重传）才算确认对端此时可达。连续
//! [`PROBE_AFTER`] 没动静才每隔 [`PROBE_EVERY`] 发一次探测，免得高丢包线路误判；
//! 连续 [`DEAD_AFTER`] 毫无应答才判死。
use std::time::{Duration, Instant};

/// 这么久没等到回复，才开始发存活探测。
pub(crate) const PROBE_AFTER: Duration = Duration::from_millis(1000);
/// 仍无应答时，两次探测之间的间隔。
pub(crate) const PROBE_EVERY: Duration = Duration::from_millis(300);
/// 连续这么久既没等到回复、也没收到新的探测应答，判定这条 QUIC 路径已断。
pub(crate) const DEAD_AFTER: Duration = Duration::from_millis(3400);

/// 一次检查后的动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// 继续等到这个时刻再查。
    Wait(Instant),
    /// 发出一次双向存活探测，并在这个时刻再查。
    Probe(Instant),
    /// 判定路径已断。
    Dead,
}

#[derive(Clone, Debug)]
pub(crate) struct Liveness {
    since: Instant,
    next_probe: Instant,
}

impl Liveness {
    pub(crate) fn new(now: Instant) -> Self {
        Self {
            since: now,
            next_probe: now + PROBE_AFTER,
        }
    }

    pub(crate) fn next_at(&self) -> Instant {
        self.next_probe.min(self.since + DEAD_AFTER)
    }

    /// 收到一次新的双向探测应答，重新开始计时。
    pub(crate) fn saw_pong(&mut self, now: Instant) -> Instant {
        self.since = now;
        self.next_probe = now + PROBE_AFTER;
        self.next_at()
    }

    pub(crate) fn tick(&mut self, now: Instant) -> Action {
        if now >= self.since + DEAD_AFTER {
            return Action::Dead;
        }
        if now >= self.next_probe {
            self.next_probe = now + PROBE_EVERY;
            return Action::Probe(self.next_at());
        }
        Action::Wait(self.next_at())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_probes_then_declares_dead_under_five_seconds() {
        let start = Instant::now();
        let mut live = Liveness::new(start);
        let mut now;
        let mut probes = Vec::new();
        loop {
            now = live.next_at();
            match live.tick(now) {
                Action::Wait(_) => {}
                Action::Probe(_) => probes.push(now.duration_since(start)),
                Action::Dead => break,
            }
        }
        let elapsed = now.duration_since(start);
        assert!(elapsed >= DEAD_AFTER && elapsed < Duration::from_secs(5));
        assert!(probes.len() >= 6, "probes: {probes:?}");
        assert!(probes[0] >= PROBE_AFTER);
    }

    #[test]
    fn pong_resets_probing_and_deadline() {
        let start = Instant::now();
        let mut live = Liveness::new(start);
        assert!(matches!(live.tick(start + PROBE_AFTER), Action::Probe(_)));
        let pong_at = start + PROBE_AFTER + Duration::from_millis(200);
        let next = live.saw_pong(pong_at);
        assert_eq!(next, pong_at + PROBE_AFTER);
        // 即使过了最初的判死时刻，只要中间收到过新应答就不会误判。
        assert!(!matches!(
            live.tick(start + DEAD_AFTER + Duration::from_millis(100)),
            Action::Dead
        ));
    }
}
