//! 从 `factory` 拆出：`wire`、`open_ports`、`advance`。

use super::*;

impl PlantFactory {
    pub(super) fn wire(&mut self, factory: &mut Factory) {
        let mut want = Vec::new();
        for terminal in self.site.terminals().collect::<Vec<_>>() {
            let powers = self.site.power_ports(terminal);
            let each = self
                .site
                .demand(terminal)
                .div_ceil(powers.len().max(1) as u64);
            want.extend(powers.into_iter().map(|p| (p, terminal, each)));
        }
        let mut rows = self.loads.lock();
        let same = rows.len() == want.len()
            && want
                .iter()
                .all(|(p, t, _)| rows.get(p).is_some_and(|o| o.terminal == *t));
        if !same {
            let specs: Vec<(BlockPos, SiteSpec)> = want
                .iter()
                .map(|&(p, ..)| {
                    let spec = SiteSpec {
                        tier: MAX_TIER,
                        width: 1,
                        priority: PRIORITY,
                        kind: SiteKind::Store {
                            capacity: 0,
                            leak: 0,
                            charge: ChargeMode::FreeOnly,
                        },
                    };
                    (p, spec)
                })
                .collect();
            drop(rows);
            factory.set_site_terminals_for(OWNER, &specs);
            rows = self.loads.lock();
            rows.clear();
        }
        for (pos, terminal, demand) in want {
            let Some(index) = factory.power.site_store(pos) else {
                continue;
            };
            let row = rows.entry(pos).or_insert(Outlet {
                terminal,
                index,
                demand: 0,
                granted: 0,
                port: None,
            });
            (row.index, row.demand) = (index, demand);
        }
        drop(rows);
        self.ports = self
            .site
            .item_ports()
            .filter_map(|(pos, _)| {
                let id = factory.machines.machine_at(pos)?;
                Some((pos, factory.plant.machine_handle(id)?))
            })
            .collect();
        self.open_ports();
    }

    /// 物品口默认不收任何物品，按本厂的设备开出进料与出料的容量；流体口只走流体。
    pub(super) fn open_ports(&self) {
        let catalog = self.site.catalog();
        for (pos, kind, hall) in self.site.ports_by_hall() {
            Ports(&self.ports).with(pos, |m| {
                if !m.tanks_in.is_empty() || !m.tanks_out.is_empty() {
                    return;
                }
                for d in catalog.devices.iter().filter(|d| d.hall == hall) {
                    for recipe in d.recipes() {
                        let (side, goods) = match kind {
                            PortKind::In => (&mut m.input, &recipe.inputs),
                            _ => (&mut m.output, &recipe.outputs),
                        };
                        for &(item, _) in goods {
                            side.set_capacity(item, PORT_CAP);
                        }
                    }
                }
            });
        }
    }

    /// 工场推进之后按同样的游戏时间运转厂房。
    pub fn advance(&mut self, ms: u64) {
        let mut power = BTreeMap::<BlockPos, u64>::new();
        for o in self.loads.lock().values() {
            *power.entry(o.terminal).or_default() += o.granted;
        }
        let power = |p| power.get(&p).copied().unwrap_or(0);
        self.site.run(ms, power, &mut Ports(&self.ports));
    }
}
