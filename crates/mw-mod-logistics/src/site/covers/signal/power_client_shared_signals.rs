//! 从 `signal` 拆出：`power_client_shared_signals`、`rebuild_signal_stores`、`finish_signals`。

use super::*;

impl PowerClient for SharedSignals {
    fn refuel(&mut self, _grid: &mut Grid, now_ms: u64) {
        let mut set = self.0.write().unwrap_or_else(|e| e.into_inner());
        if !set.is_active() || now_ms < set.next_ms {
            return;
        }
        set.clock = now_ms;
        set.receive(now_ms);
        set.next_ms = (now_ms / TICK_MS + 1) * TICK_MS;
        set.sample();
        set.apply_switches();
    }

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        let set = self.0.read().unwrap_or_else(|e| e.into_inner());
        set.is_active().then_some(set.next_ms)
    }

    fn step(&mut self, _now_ms: u64, _granted: &[Power]) {}
}

impl Covers {
    /// 重建待重建格上的机器、箱子信号件，以及开关件要停的机器。
    pub(in super::super) fn rebuild_signal_stores<C: ChestAccess>(
        &mut self,
        world: &World,
        factory: &Factory,
        chests: &mut C,
    ) {
        let mut set = self.signals.write().unwrap_or_else(|e| e.into_inner());
        for pos in self.pending.cells() {
            // 先放开，撤掉的开关件不会把机器永远停住。
            if let Some(probe) = set.machines.remove(&pos) {
                probe.set_paused(false);
                probe.set_signal_open(None); // 撤掉开关件后，受控阀回到手动开关。
            }
            set.off.remove(&pos);
            for face in 0..FACES {
                set.sensors.remove(&(pos, face));
                set.switches.remove(&(pos, face));
            }
            let machine = factory.machines.machine_at(pos);
            for (face, cfg) in self.at(pos) {
                match *cfg {
                    CoverCfg::Signal(what) => {
                        let source = match machine {
                            Some(id) => factory.machine_probe(id).map(|p| Source::Machine(p, what)),
                            None if what == SignalSource::Stock => chests
                                .chest_endpoint(world, pos)
                                .map(|(_, s)| Source::Store(s)),
                            None => None,
                        };
                        if let Some(source) = source {
                            set.sensors.insert((pos, face), source);
                        }
                    }
                    CoverCfg::Switch(need) => {
                        set.switches.insert((pos, face), need);
                        if let Some(probe) = machine.and_then(|id| factory.machine_probe(id)) {
                            set.machines.insert(pos, probe);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// 补上储罐上的信号件，新件立即取样一次，然后让开关件生效。
    pub(in super::super) fn finish_signals(
        &mut self,
        world: &World,
        factory: &Factory,
        tanks: &mut Tanks,
    ) {
        let now = factory.plant.now_ms();
        let cells = self.pending.cells();
        let mut set = self.signals.write().unwrap_or_else(|e| e.into_inner());
        set.clock = now;
        for &pos in &cells {
            for (face, cfg) in self.at(pos) {
                let stock = matches!(cfg, CoverCfg::Signal(SignalSource::Stock));
                if stock && factory.machines.machine_at(pos).is_none() {
                    if let Some(t) = tanks.tank_at(world, pos) {
                        set.sensors.insert((pos, face), Source::Tank(t));
                    }
                }
                let key = (pos, face);
                if !set.levels.contains_key(&key) {
                    if let Some(level) = set.sensors.get(&key).map(Source::read) {
                        set.put(key, Some(level));
                    }
                }
            }
        }
        set.next_ms = (now / TICK_MS + 1) * TICK_MS;
        for pos in cells {
            set.apply_switch(pos);
        }
    }
}
