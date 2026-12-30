//! 从 `catalyst` 拆出：`next_event_ms`、`advance`、`preview` 等。

use super::*;

impl Forge {
    /// 距下一个会改变状态的时刻（批次完工、催化液够用）还有多少毫秒。
    pub fn next_event_ms(&self) -> Option<u64> {
        let mut ev = self.running.iter().map(|r| r.0 as u64).min();
        if self.waiting > 0 && self.running.len() < self.cap() {
            if let (Some(Blocked::Catalyst { .. }), Some(t)) =
                (self.blocked(), self.ms_until_enough())
            {
                ev = Some(ev.map_or(t.max(1), |e| e.min(t.max(1))));
            }
        }
        ev
    }

    /// 推进 `dt_ms` 毫秒，在批次完工、催化液够用这些时刻精确切段。
    pub fn advance(&mut self, mut dt_ms: u64) {
        self.fill();
        while dt_ms > 0 {
            let step = self.next_event_ms().map_or(dt_ms, |n| n.min(dt_ms));
            self.regen(step);
            self.clock_ms += step;
            dt_ms -= step;
            for r in self.running.iter_mut() {
                r.0 -= step as u32;
            }
            let (fin, rest): (Vec<Run>, Vec<Run>) =
                self.running.iter().copied().partition(|r| r.0 == 0);
            self.residue_ml += fin.iter().map(|r| r.1).sum::<u64>();
            self.done += fin.len() as u32;
            self.running = rest;
            self.fill();
        }
    }

    /// 订单预览：以当前状态向前模拟到所有批次开工，返回每批开工时刻比无阻碍时晚多少毫秒
    /// （只列晚了的），以及全部批次完工的时刻。再生跟不上时第几批将等待一目了然。
    pub fn preview(&self, batches: u32) -> Preview {
        let mut f = self.clone();
        f.starts.clear();
        f.waiting = batches;
        let origin = f.clock_ms;
        let cap = f.cap() as u64;
        f.fill();
        while f.waiting > 0 || !f.running.is_empty() {
            // 没有后续事件说明卡死（例如残液罐永远放不下），预览到此为止。
            let Some(t) = f.next_event_ms() else { break };
            f.advance(t);
        }
        let waits = f
            .starts
            .iter()
            .enumerate()
            .filter_map(|(i, &s)| {
                let ideal = origin + (i as u64 / cap) * f.batch_ms as u64;
                (s > ideal).then_some((i as u32 + 1, s - ideal))
            })
            .collect();
        Preview {
            waits,
            finish_ms: f.clock_ms - origin,
        }
    }
}

impl Forge {
    /// 导出可存档状态。
    pub fn save(&self) -> Saved {
        Saved {
            mode: self.mode,
            catalyst_ml: self.catalyst_ml,
            residue_ml: self.residue_ml,
            waiting: self.waiting,
            running: self.running.clone(),
            regen_acc: self.regen_acc,
            clock_ms: self.clock_ms,
            done: self.done,
            consumed_ml: self.consumed_ml,
        }
    }

    /// 从存档恢复状态。
    pub fn load(&mut self, s: &Saved) {
        self.mode = s.mode;
        self.catalyst_ml = s.catalyst_ml;
        self.residue_ml = s.residue_ml;
        self.waiting = s.waiting;
        self.running = s.running.clone();
        self.regen_acc = s.regen_acc;
        self.clock_ms = s.clock_ms;
        self.done = s.done;
        self.consumed_ml = s.consumed_ml;
    }
}
