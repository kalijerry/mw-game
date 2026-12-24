//! 从 `state` 拆出：`advance_with_steam`、`burn`、`transition` 等。

use super::*;

pub(super) fn bit(row: usize, col: usize) -> u32 {
    1 << (row * COLS + col)
}

impl Core {
    /// 推进 `dt_ms`，同时让蒸汽口按 `draw` 从堆壳取热。
    pub fn advance_with_steam(&mut self, mut dt_ms: u64, mut draw: SteamDraw) -> Step {
        let mut out = Step {
            energy_mu: 0,
            mode: self.mode,
            events: Vec::new(),
            discarded_cooling_x24: 0,
            steam_heat_x24: 0,
        };
        while dt_ms != 0 {
            let r = self.current_rates();
            let take = draw.take(self.shell_x24, r.shell_heat_x24);
            let net = r.shell_heat_x24.saturating_sub_unsigned(take.per_ms);
            let dt = self
                .deadline(net)
                .unwrap_or(dt_ms)
                .min(take.ms.unwrap_or(dt_ms))
                .min(dt_ms);
            let steam = take.per_ms * dt;
            draw.budget_x24 -= steam;
            out.steam_heat_x24 += steam;
            let heat = i128::from(self.shell_x24) + i128::from(net) * i128::from(dt);
            if heat < 0 {
                out.discarded_cooling_x24 += heat.unsigned_abs()
            }
            self.shell_x24 = heat.max(0) as i64;
            // Active intervals cannot outlast a single loaded rod.
            let half = r.power_x2 * dt + u64::from(self.half_mu);
            out.energy_mu += half / 2;
            self.half_mu = half % 2 != 0;
            self.burn(dt, &mut out.events);
            self.transition(&mut out.events);
            dt_ms -= dt;
        }
        out.mode = self.mode;
        out
    }

    pub(super) fn burn(&mut self, dt: u64, events: &mut Vec<Event>) {
        let used = self.mode.factor().saturating_mul(dt);
        if used == 0 {
            return;
        }
        for (r, row) in self.life.iter_mut().enumerate() {
            for (c, life) in row.iter_mut().enumerate() {
                if *life == 0 {
                    continue;
                }
                *life = life.saturating_sub(used);
                if *life == 0 {
                    events.push(Event::RodSpent {
                        row: r as u8,
                        col: c as u8,
                    })
                }
            }
        }
    }

    pub(super) fn transition(&mut self, events: &mut Vec<Event>) {
        if self.manual_stop {
            return;
        }
        self.absorb_coolant();
        let heat = self.shell_x24;
        let l = self.layout.lines();
        match self.mode {
            Mode::Full if heat >= l.high => {
                self.mode = Mode::Derated;
                events.push(Event::Derated)
            }
            Mode::Derated if heat >= l.stop => {
                self.mode = Mode::Stopped;
                events.push(Event::Stopped);
                if !self.layout.cells.iter().flatten().any(|&c| c == Cell::Sink) {
                    events.push(Event::NoCooling)
                }
            }
            Mode::Derated if heat <= l.low => {
                self.mode = Mode::Full;
                events.push(Event::Recovered)
            }
            Mode::Stopped if heat <= l.start => {
                self.mode = Mode::Full;
                events.push(Event::Restarted)
            }
            _ => {}
        }
    }
}
