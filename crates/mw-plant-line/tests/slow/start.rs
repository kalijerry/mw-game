//! 从 `slow` 拆出：`start`、`step`、`batches`。

use super::*;

impl Slow {
    pub(super) fn start(&mut self, conditions: &Conditions) {
        let mut order = BTreeSet::new();
        for (id, outputs) in &conditions.open {
            let Some(first) = self.devices.iter().find(|(_, g)| *g == id) else {
                continue;
            };
            let mut outputs = outputs.clone();
            if outputs.is_empty() {
                let recipe = &self.recipes[id];
                outputs = goods(&recipe.outputs, &recipe.fluids.outputs);
            }
            let full =
                |r: Res| self.wanted(r) && get(&self.ledger.stock, r) >= self.buffer * piece(r).1;
            if outputs.iter().any(|&(r, _)| full(r)) {
                continue;
            }
            order.insert((*first.0, id.clone(), outputs));
        }
        loop {
            let mut any = false;
            for (_, id, outputs) in &order {
                any |= self.try_start(id, outputs);
            }
            if !any {
                break;
            }
        }
    }

    pub fn step(&mut self, conditions: &Conditions) {
        let l = &mut self.ledger;
        pipe(
            &mut l.inbound,
            &mut l.stock,
            &BTreeSet::new(),
            &mut self.credit.0,
            self.rates.0,
        );
        self.start(conditions);
        let mut power = conditions.power;
        self.running.sort_by(|a, b| {
            let left = (a.started, &a.group, Reverse(a.progress));
            left.cmp(&(b.started, &b.group, Reverse(b.progress)))
        });
        let mut kept = Vec::new();
        for mut batch in std::mem::take(&mut self.running) {
            let mode = self.recipes[&batch.group].modes[0];
            if mode.power <= power {
                power -= mode.power;
                batch.progress += TICK_MS;
            }
            if batch.progress < mode.duration_ms {
                kept.push(batch);
                continue;
            }
            for &(res, k) in &batch.outputs {
                change(&mut self.ledger.reserved, res, -(k as i64));
                let inside = self.wanted(res);
                let l = &mut self.ledger;
                let to = if inside { &mut l.stock } else { &mut l.ready };
                change(to, res, k as i64);
            }
        }
        self.running = kept;
        let l = &mut self.ledger;
        pipe(
            &mut l.ready,
            &mut l.delivered,
            &conditions.held,
            &mut self.credit.1,
            self.rates.1,
        );
        self.tick += 1;
    }

    pub fn batches(&self) -> Vec<Item> {
        let mut out: Vec<Item> = self
            .running
            .iter()
            .map(|b| (b.group.clone(), b.started, b.progress, b.outputs.clone()))
            .collect();
        out.sort();
        out
    }
}
