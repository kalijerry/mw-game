//! 办事处：按分项收货、检测、封箱或结款。

use crate::board::{add, Check, Stage, Stock};
use crate::{Board, Book, Contract, Depot, Kind, Progress, BATCH, BATCH_MS, SAMPLE_MS, TICK_MS};

/// `progress` 现在这一期的分项各要什么：分项名到要交的货。
pub(crate) fn wanted<'a>(c: &'a Contract, p: &Progress) -> Vec<(&'a str, &'a Stock)> {
    let Some(phase) = c.phases.get(p.phase) else {
        return Vec::new();
    };
    let lots = phase.lots.iter().filter_map(|lot| {
        if p.is_swapped(&lot.id) {
            return Some((lot.id.as_str(), &lot.swap));
        }
        let at = p.lots.get(&lot.id).map_or(0, |s| s.spec);
        let spec = lot.specs.get(at).or_else(|| lot.specs.first())?;
        Some((lot.id.as_str(), &spec.items))
    });
    lots.collect()
}

fn complete(need: &Stock, have: &Stock) -> bool {
    need.iter()
        .all(|(k, n)| have.get(k).copied().unwrap_or(0) >= *n)
}

impl Board {
    /// 把各办事处进货格里用得上的货收进分项，用不上的退到出货格。
    pub(crate) fn receive(&mut self, book: &Book, depot: &mut dyn Depot) {
        for (at, office) in &mut self.offices {
            let Some(id) = office.contract.clone().filter(|_| office.powered) else {
                continue;
            };
            let (Some(c), Some(p)) = (book.get(&id), self.active.get_mut(&id)) else {
                office.contract = None;
                continue;
            };
            let needs = wanted(c, p);
            for (item, mut left) in depot.peek(*at) {
                let mut used = false;
                for &(lot, need) in &needs {
                    let Some(&want) = need.get(&item) else {
                        continue;
                    };
                    used = true;
                    if p.stage != Stage::Gathering || left == 0 {
                        continue;
                    }
                    let state = p.lots.entry(lot.to_owned()).or_default();
                    let room = want.saturating_sub(state.held(&item));
                    let got = depot.take(*at, &item, room.min(left));
                    add(&mut state.queue, &item, got);
                    left -= got.min(left);
                }
                // 本期一个分项都不要的东西原样退回产线。
                if !used {
                    let got = depot.take(*at, &item, left);
                    add(&mut office.owed, &item, got);
                }
            }
        }
    }

    /// 一刻：免检的直接入账，其余按分项顺序占检测台。
    pub(crate) fn inspect(&mut self, book: &Book) {
        let mut passed = Vec::new();
        for (_, office) in &mut self.offices {
            let Some(id) = office.contract.clone().filter(|_| office.powered) else {
                continue;
            };
            let (Some(c), Some(p)) = (book.get(&id), self.active.get_mut(&id)) else {
                continue;
            };
            if p.stage != Stage::Gathering {
                continue;
            }
            let needs = wanted(c, p);
            let mut benches = office.benches;
            for &(lot, _) in &needs {
                let state = p.lots.entry(lot.to_owned()).or_default();
                if state.sample == Check::Passed {
                    for (item, n) in std::mem::take(&mut state.queue) {
                        add(&mut state.accepted, &item, n);
                    }
                    if let Some((batch, _)) = state.bench.take() {
                        for (item, n) in batch {
                            add(&mut state.accepted, &item, n);
                        }
                    }
                }
            }
            // 样品优先上台。
            for &(lot, need) in &needs {
                let Some(state) = p.lots.get_mut(lot) else {
                    continue;
                };
                // 样品每样一件，从收下的货里挑。
                if let Some(sample) = &mut state.sampling {
                    for item in need.keys() {
                        if sample.contains_key(item) {
                            continue;
                        }
                        for pile in [&mut state.queue, &mut state.accepted] {
                            if let Some(n) = pile.get_mut(item) {
                                *n -= 1;
                                if *n == 0 {
                                    pile.remove(item);
                                }
                                add(sample, item, 1);
                                break;
                            }
                        }
                    }
                }
                let ready = state.sampling.as_ref();
                let ready = ready.is_some_and(|s| need.keys().all(|k| s.contains_key(k)));
                if state.sample == Check::None && ready {
                    state.sample = Check::Testing(SAMPLE_MS);
                }
                if let Check::Testing(left) = state.sample {
                    if benches == 0 {
                        continue;
                    }
                    benches -= 1;
                    if left > TICK_MS {
                        state.sample = Check::Testing(left - TICK_MS);
                    } else {
                        state.sample = Check::Passed;
                        for (item, n) in state.sampling.take().unwrap_or_default() {
                            add(&mut state.accepted, &item, n);
                        }
                        passed.push("sample".to_owned());
                    }
                }
            }
            for &(lot, _) in &needs {
                let Some(state) = p.lots.get_mut(lot) else {
                    continue;
                };
                if benches == 0 || state.sampling.is_some() || state.sample == Check::Passed {
                    continue;
                }
                if state.bench.is_none() {
                    let mut room = BATCH;
                    let mut batch = Stock::new();
                    state.queue.retain(|item, n| {
                        let k = room.min(*n);
                        room -= k;
                        *n -= k;
                        add(&mut batch, item, k);
                        *n > 0
                    });
                    if !batch.is_empty() {
                        state.bench = Some((batch, BATCH_MS));
                    }
                }
                if let Some((batch, left)) = state.bench.take() {
                    benches -= 1;
                    if left > TICK_MS {
                        state.bench = Some((batch, left - TICK_MS));
                    } else {
                        for (item, n) in batch {
                            add(&mut state.accepted, &item, n);
                        }
                        passed.push("batch".to_owned());
                    }
                }
            }
        }
        self.milestones.append(&mut passed);
        self.finish_gathering(book);
    }

    /// 分项全齐的合同：就地结款，或封成套箱。
    fn finish_gathering(&mut self, book: &Book) {
        let ready: Vec<String> = self
            .active
            .iter()
            .filter(|(id, p)| {
                let Some(c) = book.get(id).filter(|_| p.office.is_some()) else {
                    return false;
                };
                p.stage == Stage::Gathering
                    && wanted(c, p).iter().all(|&(lot, need)| {
                        p.lots.get(lot).is_some_and(|s| complete(need, &s.accepted))
                    })
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in ready {
            let Some(c) = book.get(&id) else { continue };
            let Some(p) = self.active.get_mut(&id) else {
                continue;
            };
            let Some(at) = p.office else { continue };
            let phase = &c.phases[p.phase];
            let narrow = c.site.as_ref().is_some_and(|s| s.oversize);
            let open = self.offices.iter().any(|o| o.0 == at && o.1.exit);
            if narrow && !open {
                continue;
            }
            let Some(p) = self.active.get_mut(&id) else {
                continue;
            };
            match (&c.site, c.kind) {
                (Some(rule), Kind::Project) => {
                    for lot in phase.lots.iter().filter(|l| l.specs.len() > 1) {
                        let n = p.lots.get(&lot.id).map_or(0, |s| s.spec);
                        if let Some(spec) = lot.specs.get(n).filter(|_| !p.is_swapped(&lot.id)) {
                            p.chosen.insert(lot.id.clone(), spec.id.clone());
                        }
                    }
                    p.stage = Stage::Shipping;
                    p.packed_at = at;
                    p.lots.clear();
                    let item = rule.crate_item.clone();
                    let crates = phase.crates;
                    if let Some(office) = self.office_mut(at) {
                        add(&mut office.owed, &item, crates);
                    }
                    self.milestones.push("crates".to_owned());
                }
                _ => {
                    let reward = phase.reward.clone();
                    self.advance_phase(c, &id);
                    if let Some(office) = self.office_mut(at) {
                        for (item, n) in reward {
                            add(&mut office.owed, &item, n);
                        }
                    }
                }
            }
        }
    }

    /// 这一期验收完：进下一期，或整张合同办结。
    pub(crate) fn advance_phase(&mut self, c: &Contract, id: &str) {
        let Some(p) = self.active.get_mut(id) else {
            return;
        };
        p.phase += 1;
        p.stage = Stage::Gathering;
        p.lots.clear();
        p.received = 0;
        if c.kind == Kind::Project {
            self.milestones.push(format!("phase:{id}:{}", p.phase));
        }
        if p.phase >= c.phases.len() {
            if let Some((site, _)) = p.site {
                let done = crate::Finished {
                    office: p.packed_at,
                    site,
                    specs: std::mem::take(&mut p.chosen),
                };
                self.finished.insert(id.to_owned(), done);
            }
            self.active.remove(id);
            *self.done.entry(id.to_owned()).or_default() += 1;
            self.milestones.push(format!("done:{id}"));
            for (_, office) in &mut self.offices {
                if office.contract.as_deref() == Some(id) {
                    office.contract = None;
                }
            }
        }
    }
}
