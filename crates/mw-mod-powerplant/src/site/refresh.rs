//! 从 `site` 拆出：`refresh`、`relink`。

use super::*;

impl PowerPlantSite {
    pub(super) fn refresh(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        let now = factory.plant.now_ms();
        let mut rows = self.plants.rows.write().unwrap_or_else(|e| e.into_inner());
        let mut keep = BTreeSet::new();
        let mut refill: Vec<(BlockPos, Vec<u64>)> = Vec::new();
        for &pos in &self.tracked {
            let Some(&(kind, tier)) = world.block(pos).and_then(|b| self.controllers.get(&b))
            else {
                continue;
            };
            let Some(info) = formed(pos) else { continue };
            let ports: Vec<(Role, BlockPos)> = info
                .ports
                .iter()
                .filter_map(|&(p, _)| Some((self.port_blocks.role(world.block(p)?)?, p)))
                .collect();
            let mut ports = ports;
            if kind == Kind::Turbine {
                ports.push((Role::Controller, pos));
            }
            let ports = Ports::new(ports);
            if !kind.ready(&ports) {
                continue;
            }
            let outlets: Vec<Outlet> = ports
                .list()
                .filter_map(|(r, p)| match r {
                    Role::Power(t) => Some(Outlet {
                        pos: p,
                        tier: t.min(tier).min(MAX_TIER),
                        index: None,
                        port: None,
                    }),
                    _ => None,
                })
                .collect();
            keep.insert(pos);
            let facing = info.facing;
            match rows.get_mut(&pos) {
                Some(plant) if plant.kind == kind => {
                    plant.ports = ports;
                    plant.outlets = outlets;
                    plant.turn = facing as u8;
                    plant.cells.clone_from(&info.cells);
                }
                _ => {
                    let (device, last_ms) = match self.pending.remove(&pos) {
                        Some(s) if s.kind == kind => match kind.restore(&s.bytes) {
                            Some(d) => {
                                refill.push((pos, s.buffered));
                                (d, s.last_ms.min(now))
                            }
                            None => (kind.new_device(tier), now),
                        },
                        _ => (kind.new_device(tier), now),
                    };
                    rows.insert(
                        pos,
                        Plant {
                            kind,
                            device,
                            ports,
                            outlets,
                            turn: facing as u8,
                            last_ms,
                            granted: 0,
                            cells: info.cells.clone(),
                            lit_until: 0,
                            generating_until: 0,
                            active: false,
                            full: false,
                            meter: Default::default(),
                        },
                    );
                }
            }
            if kind == Kind::Fusion {
                if let Some(plant) = rows.get_mut(&pos) {
                    self.magnets.sync(plant.device.as_mut(), world, pos, facing);
                }
            }
            if kind == Kind::Fission {
                if let Some(plant) = rows.get_mut(&pos) {
                    self.well
                        .sync(plant.device.as_mut(), world, pos, facing, &self.changed);
                }
            }
        }
        rows.retain(|pos, _| keep.contains(pos));
        let want: Vec<(BlockPos, SiteSpec)> = rows
            .values()
            .flat_map(|p| {
                p.outlets.iter().map(move |o| {
                    (
                        o.pos,
                        SiteSpec {
                            tier: o.tier,
                            width: 1,
                            priority: PRIORITY,
                            kind: if p.kind.is_load() {
                                // 负载设备的口只要一个电网节点当锚点：零容量、不漏电、只收免费电源的余电。
                                SiteKind::Store {
                                    capacity: 0,
                                    leak: 0,
                                    charge: ChargeMode::FreeOnly,
                                }
                            } else {
                                SiteKind::Source {
                                    kind: p.kind.source_kind(),
                                    max_output: port_rating(o.tier),
                                }
                            },
                        },
                    )
                })
            })
            .collect();
        factory.set_site_terminals_for("powerplant", &want);
        for plant in rows.values_mut() {
            for o in &mut plant.outlets {
                o.index = if plant.kind.is_load() {
                    factory.power.site_store(o.pos)
                } else {
                    factory.power.site_source(o.pos)
                };
            }
        }
        // 刚从存档接手的设备把发电缓冲装回去，按口的顺序，装不下的丢弃。
        for (pos, buffered) in refill {
            let Some(plant) = rows.get(&pos).filter(|p| !p.kind.is_load()) else {
                continue;
            };
            for (o, mu) in plant.outlets.iter().zip(buffered) {
                if let Some(i) = o.index {
                    let room = o.buffer().saturating_sub(factory.plant.grid().fuel(i));
                    factory.plant.grid_mut().add_fuel(i, mu.min(room));
                }
            }
        }
    }

    /// 口机器晚于结构出现（读档、区块加载）时据位置补接句柄，并给新接上的口开容量。
    pub fn relink(&mut self, factory: &Factory) {
        let mut rows = self.plants.rows.write().unwrap_or_else(|e| e.into_inner());
        for plant in rows.values_mut() {
            let fresh = plant.ports.relink(factory);
            for (role, pos) in fresh {
                plant
                    .kind
                    .open_port(role, pos, &plant.ports, &self.plants.ids);
            }
        }
    }
}
