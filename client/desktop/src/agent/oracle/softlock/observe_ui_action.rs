//! 从 `softlock` 拆出：`observe_ui_action`、`observe_death`、`check_movement`。

use super::*;

impl SoftlockDetector {
    /// 记录一次界面操作及其执行后的状态摘要，检出重复操作无响应。
    pub fn observe_ui_action(
        &mut self,
        sim_tick: u64,
        frame_index: u64,
        action: &str,
        digest: u64,
        next_seq: &mut impl FnMut() -> u64,
    ) -> Option<OracleEvent> {
        let same = self
            .last_ui
            .as_ref()
            .is_some_and(|(k, d)| k == action && *d == digest);
        if same {
            self.ui_repeat = self.ui_repeat.saturating_add(1);
        } else {
            self.last_ui = Some((action.to_string(), digest));
            self.ui_repeat = 1;
            self.ui_alerted = false;
        }
        if self.ui_alerted || self.ui_repeat < self.cfg.repeat_ui_limit {
            return None;
        }
        self.ui_alerted = true;
        Some(event(
            next_seq(),
            sim_tick,
            frame_index,
            Severity::Major,
            format!("界面操作 {action:?} 连续 {} 次无状态响应", self.ui_repeat),
            json!({"subtype": "repeated_ui_no_op", "action": action, "repeats": self.ui_repeat}),
            None,
        ))
    }

    /// 记录一次玩家死亡时间，检出短时间内重复死亡循环。
    pub fn observe_death(
        &mut self,
        sim_tick: u64,
        frame_index: u64,
        elapsed_ms: u64,
        location: Option<[Coord; 3]>,
        next_seq: &mut impl FnMut() -> u64,
    ) -> Option<OracleEvent> {
        self.deaths_ms.push_back(elapsed_ms);
        let cutoff = elapsed_ms.saturating_sub(self.cfg.death_window_ms);
        while self.deaths_ms.front().is_some_and(|&t| t < cutoff) {
            self.deaths_ms.pop_front();
        }
        if self.deaths_ms.len() < self.cfg.death_loop_count {
            self.death_alerted = false;
            return None;
        }
        if self.death_alerted {
            return None;
        }
        self.death_alerted = true;
        Some(event(
            next_seq(),
            sim_tick,
            frame_index,
            Severity::Major,
            format!(
                "{} 毫秒内连续死亡 {} 次",
                self.cfg.death_window_ms,
                self.deaths_ms.len()
            ),
            json!({"subtype": "death_loop", "deaths": self.deaths_ms.len(), "window_ms": self.cfg.death_window_ms}),
            location,
        ))
    }

    pub(super) fn check_movement(
        &mut self,
        s: &SoftlockSample,
        next_seq: &mut impl FnMut() -> u64,
    ) -> Option<OracleEvent> {
        if !s.moving {
            self.move_anchor = None;
            self.move_alerted = false;
            return None;
        }
        let Some((anchor, tick)) = self.move_anchor else {
            self.move_anchor = Some((s.position, s.sim_tick));
            self.move_alerted = false;
            return None;
        };
        let dist = (0..3)
            .map(|i| (s.position[i] - anchor[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        if dist >= self.cfg.move_eps {
            self.move_anchor = Some((s.position, s.sim_tick));
            self.move_alerted = false;
            return None;
        }
        let stalled = s.sim_tick.saturating_sub(tick);
        if self.move_alerted || stalled < self.cfg.move_stall_ticks {
            return None;
        }
        self.move_alerted = true;
        Some(event(
            next_seq(),
            s.sim_tick,
            s.frame_index,
            Severity::Major,
            format!("持续移动 {stalled} 拍几乎无位移（{dist:.3}）"),
            json!({"subtype": "stuck_movement", "stalled_ticks": stalled, "displacement": dist}),
            s.location,
        ))
    }
}
