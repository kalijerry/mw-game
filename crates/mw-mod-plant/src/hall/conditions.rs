//! 从 `hall` 拆出：`conditions`、`tick`。

use super::*;
use mw_yield::{grade, Factor, Reading, Scale, CLEANLINESS};

const GAUGE: Scale = Scale {
    factor: Factor::Precision,
    steps: &[(6, 1000), (5, 875)],
};

impl Hall {
    pub(super) fn conditions(
        &self,
        catalog: &Catalog,
        checking: bool,
        power: u64,
        drained: &BTreeSet<Res>,
    ) -> Conditions {
        let mut out = Conditions {
            power: power.saturating_sub(self.filter_draw()),
            extra_ms: self.crew.extra_ms(),
            ..Conditions::default()
        };
        let ready = !checking
            && self.formed.is_some()
            && self
                .assessment
                .as_ref()
                .is_some_and(|a| a.missing.is_empty());
        let percent = self.air.percent();
        if !ready || percent < self.required {
            return out;
        }
        for (id, group) in self.line.groups() {
            let spec = catalog
                .devices
                .iter()
                .find(|d| d.model == id.model && d.recipes().any(|r| r.id == id.recipe & !TUNED));
            let mut outputs = Vec::new();
            if let Some(spec) = spec.filter(|s| s.graded || s.window) {
                outputs = group.nominal_outputs();
                if let Some(first) = outputs.first_mut() {
                    let mut readings = Vec::new();
                    if spec.graded {
                        let clean = self.crew.graded_at(percent);
                        let limit = catalog
                            .rinse_limits
                            .get(&spec.model)
                            .copied()
                            .unwrap_or(100);
                        readings.push(Reading {
                            scale: &CLEANLINESS,
                            value: u32::from(clean.min(limit)),
                        });
                        readings.extend(spec.precision.map(|tier| Reading {
                            scale: &GAUGE,
                            value: u32::from(tier),
                        }));
                    }
                    if spec.window {
                        readings.push(self.window_reading(spec, id.recipe));
                    }
                    let Some(batch) = grade(first.1 as u32, &readings) else {
                        continue;
                    };
                    first.1 = u64::from(batch.good);
                    if let Some(item) = spec.scrap.filter(|_| batch.scrap > 0) {
                        outputs.push((Res::Item(item), u64::from(batch.scrap)));
                    }
                }
            }
            let made = group.nominal_outputs();
            if made.iter().any(|(res, _)| drained.contains(res)) {
                if outputs.is_empty() {
                    outputs = made;
                }
                outputs.retain(|(res, _)| !drained.contains(res));
            }
            out.open.insert(id.clone(), outputs);
        }
        out
    }

    /// 推进一刻。`power` 是本刻实得电力。
    pub fn tick(&mut self, catalog: &Catalog, checking: bool, power: u64, io: &mut dyn HallIo) {
        self.power = Some(power);
        if let (Some(assessment), Some(formed)) = (&self.assessment, &self.formed) {
            let powered = power >= self.filter_draw() && power > 0;
            let sealed = self.open_doors.is_empty();
            let mut supply = assessment.supply(&formed.interior, sealed, powered);
            // 开门沿用瞬时降级。进货车经过时占用新风，风量不足延长恢复时间。
            let carts = self.haul.trips.iter().filter(|t| !t.outbound).count() as u64;
            supply.airflow = supply.airflow.saturating_sub(carts * 20);
            self.air.advance(TICK_MS, supply);
        }
        // 读档后生产状态还没接回：车先停在路上。这时到站的货记进空账本，接回时会被整个盖掉。
        if self.saved_line.is_some() {
            return;
        }
        let floor = Floor {
            catalog,
            ports: &self.ports,
            devices: &self.devices,
            speed: self.crew.cart_speed(),
            interior: self.formed.as_ref().map(|f| &f.interior),
        };
        self.haul
            .arrive(&floor, &mut self.aisles, &mut self.line, io);
        // 哪种产物在口外堵住，就只把哪种留在厂内的出库缓冲里，满了才停掉做它的设备。
        let outlets = floor.ports(PortKind::Out).count() as u64;
        self.line.output.per_second = outlets * PORT_RATE;
        let mut drained = catalog.drains.clone();
        drained.retain(|&res| {
            self.line.makes(res) && !floor.ports(PortKind::Out).any(|p| io.takes(p, res))
        });
        for res in &drained {
            self.line.ledger.ready.remove(res);
            self.line.ledger.delivered.remove(res);
        }
        self.run_trial(catalog);
        let mut conditions = self.conditions(catalog, checking, power, &drained);
        let delivered = self.line.ledger.delivered.iter();
        let stuck = delivered.filter(|(r, &n)| n >= outlets * PORT_RATE * r.per_piece());
        conditions.held = stuck.map(|(&r, _)| r).collect();
        self.line.advance(TICK_MS, &conditions);
        self.gauge.record(&self.line, &conditions);
        if self.formed.is_some() && !checking && power >= self.demand() {
            let draw = self.line.groups().map(|(_, g)| g.busy() * g.power()).sum();
            let shipped = self.haul.shipped.values().sum::<u64>() / 100;
            let lost = self.line.losses().map(|(_, n)| n).sum();
            if self.trial.tick(draw, shipped, lost) {
                self.sync_devices(catalog, self.rigs.ready());
            }
        }
        let floor = Floor {
            catalog,
            ports: &self.ports,
            devices: &self.devices,
            speed: self.crew.cart_speed(),
            interior: self.formed.as_ref().map(|f| &f.interior),
        };
        self.haul
            .dispatch(&floor, &mut self.aisles, &mut self.line, io);
    }
}
