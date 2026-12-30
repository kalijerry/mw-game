//! 从 `site` 拆出：`put`、`enqueue`、`advance` 等。

use super::*;

impl Site {
    pub(super) fn put(&mut self, cell: Cell, piece: Option<Piece>) {
        let kept = piece.filter(|p| !matches!(p, Piece::Wire(_)));
        let old = match kept {
            Some(piece) => {
                let old = self.shown.get(&cell).copied();
                // 设置和朝向没变就是同一件，外观记录接着用。
                let same = old.filter(|o| o.piece.part() == piece.part());
                let (busy, queued) = (same.is_some_and(|o| o.busy), old.is_some_and(|o| o.queued));
                let new = Shown {
                    piece,
                    busy,
                    queued,
                    loaded: true,
                };
                self.shown.insert(cell, new)
            }
            None => self.shown.remove(&cell),
        };
        let old = old.map(|o| o.piece);
        if matches!(piece, Some(Piece::Receiver(_))) {
            self.receivers.insert(cell);
        } else {
            self.receivers.remove(&cell);
        }
        if old.is_some_and(Piece::timed) && !piece.is_some_and(Piece::timed) {
            self.buttons.remove(&cell);
            self.stood.remove(&cell);
            self.hits.remove(&cell);
        }
        if let (Some(Piece::Door { upper, .. }), None) = (old, kept) {
            self.doors.remove(&lower_half(cell, upper));
            self.retry.remove(&lower_half(cell, upper));
        }
        if piece.is_some() {
            // 那一格先前若是机器的端口，发给它的消息不能落到新来的件上。
            self.links.forget(cell);
        }
        let part = self.chips.seat(cell, piece);
        self.observers.seat(cell, piece, old);
        self.circuit.place(cell, part);
        if matches!(piece, Some(Piece::Sensor(Sensor::Clock(_)))) {
            self.clocks.insert(cell);
        } else {
            self.clocks.remove(&cell);
        }
        if let Some(Piece::Switch(..) | Piece::Sensor(_) | Piece::SignalBlock) = piece {
            let fresh = !matches!(
                old,
                Some(Piece::Switch(..) | Piece::Sensor(_) | Piece::SignalBlock)
            );
            self.refresh_source(cell, fresh);
        }
        self.note_extra_put(cell, old, piece);
        // 放下时的外观可能与强度对不上（改了设置、一步内拆了又放、上次存档留下的），核对一次。
        self.enqueue(cell);
    }

    pub(crate) fn enqueue(&mut self, cell: Cell) {
        if let Some(s) = self.shown.get_mut(&cell) {
            if !std::mem::replace(&mut s.queued, true) {
                self.queue.push_back(cell);
            }
        }
    }

    /// 推进到游戏时间 `now_ms`。`feet` 是各个身体脚下所在的格子。
    /// 第一次调用只对准时间，不补算之前的步。时间倒退时也重新对准。
    pub fn advance(&mut self, now_ms: u64, feet: &[Cell]) -> Output {
        self.run(now_ms, feet, true)
    }

    /// 同 [`Site::advance`]，用于没有人看着的维度：电路照常运算，外观和门攒到下次 `advance` 再换。
    pub fn advance_unseen(&mut self, now_ms: u64) -> Output {
        self.run(now_ms, &[], false)
    }

    pub(super) fn run(&mut self, now_ms: u64, feet: &[Cell], seen: bool) -> Output {
        let target = now_ms / STEP_MS;
        let mut signals = Vec::new();
        let mut ports = Vec::new();
        // 一次推进很多步时，同一格只留最后的样子。
        let mut writes = BTreeMap::new();
        self.stand(feet);
        let mut done = self.align(target);
        self.trace.from = done;
        self.trace.changes.clear();
        while done < target {
            if self.is_quiet(seen) {
                done = target;
                break;
            }
            done += 1;
            self.release(done);
            self.release_vibrations(done);
            self.tick_clocks(done);
            self.deliver(done);
            for cell in self.observers.tick(&mut self.circuit) {
                self.enqueue(cell);
            }
            let changes = self.circuit.step();
            let bulb_flips: Vec<Change> = if self.extra.bulbs.is_empty() {
                Vec::new()
            } else {
                changes
                    .iter()
                    .copied()
                    .filter(|c| self.extra.bulbs.contains(&c.cell))
                    .collect()
            };
            if !self.receivers.is_empty() {
                for c in changes.iter().filter(|c| self.receivers.contains(&c.cell)) {
                    self.trace.changes.push((done, c.cell, c.old));
                    if self.shown.get(&c.cell).is_some_and(|s| s.loaded) {
                        signals.push(*c);
                    }
                }
            }
            if !bulb_flips.is_empty() {
                self.step_bulbs(&bulb_flips);
            }
            self.run_chips();
            self.sample_ports(done, &mut ports);
            if done % LOOK_STEPS == 0 {
                self.note_activity();
                if seen {
                    self.look(&mut writes);
                }
            }
        }
        self.done = Some(done);
        Output {
            writes: writes.into_iter().collect(),
            signals,
            ports,
        }
    }

    /// 从哪一步接着推进。第一次推进和时间倒退时对准 `target`，按着的按钮剩余时间不变。
    pub(super) fn align(&mut self, target: u64) -> u64 {
        let done = self.done.unwrap_or(0);
        if self.done.is_some() && done <= target {
            return done;
        }
        for until in self.buttons.values_mut() {
            *until = until.saturating_sub(done) + target;
        }
        target
    }

    /// 再推进多少步都不会有变化。
    pub(super) fn is_quiet(&self, seen: bool) -> bool {
        (self.queue.is_empty() || !seen)
            && self.buttons.is_empty()
            && self.clocks.is_empty()
            && self.links.is_quiet()
            && self.chips.is_quiet()
            && self.extra.is_quiet()
            && self.observers.is_quiet()
            && !self.circuit.has_activity()
            && self.circuit.is_idle()
    }
}
