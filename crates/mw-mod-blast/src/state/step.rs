//! 从 `state` 拆出：`step`、`arm`、`expired`。

use super::*;

impl BlastState {
    pub(super) fn step(&mut self, view: &dyn BlastRead) -> Blown {
        let mut out = Blown::default();
        self.steps += 1;
        // 传完的波在下一步收走，之后的起爆另算一片，与宿主怎样切分推进无关。
        if self.wave.as_ref().is_some_and(Wave::settled) {
            self.faded.extend(self.wave.take());
        }
        if let Some(wave) = &mut self.wave {
            wave.age = wave.age.saturating_add(1);
        }
        let sites = self.expired(view);
        if !sites.is_empty() {
            let wave = self.wave.get_or_insert_with(|| {
                self.waves += 1;
                Wave::new(self.waves)
            });
            for (&p, n) in sites.iter().zip(neighbours(&sites)) {
                wave.burst(view, p, strength(n));
            }
            out.fired = sites;
        }
        let Some(wave) = &mut self.wave else {
            self.arm(view, &mut out.armed);
            return out;
        };
        let reached = wave.spread(view, CELLS_PER_STEP);
        out.broken = reached.broken;
        wave.drain();
        for p in reached.charges {
            let at = self.chain_due(p);
            self.light(p, at);
            if at < self.steps + ARM_STEPS {
                out.armed.push(p);
            }
        }
        self.arm(view, &mut out.armed);
        out
    }

    /// 正好还有 [`ARM_STEPS`] 步到期的炸药。
    pub(super) fn arm(&self, view: &dyn BlastRead, out: &mut Vec<Pos>) {
        let at = self.steps + ARM_STEPS;
        let soon = self
            .due
            .range((at, [Coord::MIN; 3])..(at + 1, [Coord::MIN; 3]));
        let charge = |p: &Pos| view.cell(*p).is_some_and(|c| c.kind == CellKind::Charge);
        out.extend(soon.map(|&(_, p)| p).filter(charge));
    }

    /// 取出到期的炸药。引信烧着时被挖走或换掉的不算；所在区块没加载的留着，过一会儿再看。
    pub(super) fn expired(&mut self, view: &dyn BlastRead) -> Vec<Pos> {
        let mut sites = Vec::new();
        if self.wave.as_ref().is_some_and(Wave::is_full) {
            return sites;
        }
        let mut fresh = BTreeSet::new();
        for _ in 0..LOOKS_PER_STEP {
            let Some(&(at, p)) = self.due.first() else {
                break;
            };
            if at > self.steps
                || sites.len() >= CHARGES_PER_STEP
                || fresh.len() >= FRESH_CHUNKS_PER_STEP
            {
                break;
            }
            self.due.pop_first();
            let cell = view.cell(p);
            if cell.is_none() {
                let later = self.steps + RETRY_STEPS;
                self.lit.insert(p, later);
                self.due.insert((later, p));
                continue;
            }
            self.lit.remove(&p);
            if cell.is_some_and(|c| c.kind == CellKind::Charge) {
                let chunk = p.map(|v| v >> 4);
                if !self.wave.as_ref().is_some_and(|w| w.covers(chunk)) {
                    fresh.insert(chunk);
                }
                sites.push(p);
            }
        }
        sites.sort_unstable();
        sites
    }
}
