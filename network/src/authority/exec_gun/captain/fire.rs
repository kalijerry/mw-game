//! 稳定座圈编号和敌舰自己的有限弹药，接入生产炮塔。

use super::{scope, EnemyShot, Engagement};
use crate::authority::exec_gun::Batteries;
use crate::authority::state::AuthorityState;
use mw_enemy_ship::{Captain, Gun, GunOrder};
use mw_gunnery::{Breech, Hull, Round, TurretId};
use mw_space_store::SpaceKey;
use mw_world::Coord;
use std::collections::BTreeMap;

pub(super) struct Seats {
    slots: Vec<Slot>,
    chambered: u32,
}

struct Slot {
    ring: [Coord; 3],
    actual: TurretId,
    gun: Gun,
}

impl Seats {
    pub(super) fn new(battery: &Batteries, key: SpaceKey, ammo: u32) -> Self {
        let mut slots: Vec<_> = battery
            .seats
            .get(&key)
            .into_iter()
            .flat_map(|seats| &seats.ids)
            .filter_map(|(&ring, &actual)| {
                let turret = *battery.rules.turret(actual)?;
                let gun = Gun {
                    id: seat_id(ring),
                    turret,
                    ap: 0,
                    he: 0,
                };
                Some(Slot { ring, actual, gun })
            })
            .collect();
        let chambered = slots
            .iter()
            .filter(|slot| slot.gun.turret.chambered().is_some())
            .count() as u32;
        let available = u64::from(ammo.saturating_sub(chambered));
        for slot in &mut slots {
            slot.gun.ap = available;
            slot.gun.he = available;
        }
        Self { slots, chambered }
    }

    pub(super) fn observations(&self) -> Vec<Gun> {
        self.slots.iter().map(|slot| slot.gun).collect()
    }

    pub(super) fn bind(&self, captain: &mut Captain, shots: &BTreeMap<[Coord; 3], u32>) {
        captain.memory.shots = self
            .slots
            .iter()
            .filter_map(|slot| Some((slot.gun.id, *shots.get(&slot.ring)?)))
            .collect();
    }

    pub(super) fn execute(
        mut self,
        battery: &mut Batteries,
        st: &AuthorityState,
        hull: &dyn Hull,
        (engagement, target): (Engagement, SpaceKey),
        orders: Vec<GunOrder>,
        (ammo, shots): (&mut u32, &mut BTreeMap<[Coord; 3], u32>),
    ) {
        let step = battery.rules.step();
        let mut target_allowed = None;
        for order in orders {
            let id = match order {
                GunOrder::Fire(id) | GunOrder::Load(id, _) | GunOrder::Unload(id) => id,
                GunOrder::Aim { turret, .. } => turret,
            };
            let Some(slot) = self.slots.iter().find(|slot| slot.gun.id == id) else {
                continue;
            };
            let Some(turret) = battery.rules.turret(slot.actual).copied() else {
                continue;
            };
            match order {
                GunOrder::Fire(_) => {
                    let at = hull.pose(step).point_out(slot.ring.map(|v| v as f64 + 0.5));
                    if *ammo == 0 || !scope::allowed(st, engagement.attacker, at) {
                        continue;
                    }
                    if !*target_allowed.get_or_insert_with(|| {
                        battery.hull(&st.decks, target, step).is_some_and(|other| {
                            scope::can_damage(st, engagement.attacker, &other, step)
                        })
                    }) {
                        continue;
                    }
                    if let Ok(shell) = battery.rules.fire(slot.actual, hull) {
                        *ammo -= 1;
                        self.chambered -= 1;
                        let count = shots.entry(slot.ring).or_default();
                        *count = count.saturating_add(1);
                        battery.shooters.insert(shell, engagement.attacker);
                        battery.enemy.flying.insert(
                            shell,
                            EnemyShot {
                                ship: engagement.ship,
                                target,
                                splash: None,
                            },
                        );
                    }
                }
                GunOrder::Load(_, kind)
                    if turret.breech == Breech::Empty && *ammo > self.chambered =>
                {
                    let round = Round {
                        caliber: turret.mount.caliber(),
                        ammo: kind,
                    };
                    // 炮塔规则管理装填中的弹；开火时才从遭遇的存档库存扣除。
                    if battery.rules.stock(hull.id(), round) == 0 {
                        battery.rules.supply(hull.id(), round, 1);
                    }
                    if battery.rules.load(slot.actual, kind).is_ok() {
                        self.chambered += 1;
                    }
                }
                GunOrder::Unload(_) if turret.chambered().is_some() => {
                    if battery.rules.unload(slot.actual).is_ok() {
                        self.chambered -= 1;
                    }
                }
                GunOrder::Aim { yaw, pitch, .. } => {
                    let _ = battery.rules.aim(slot.actual, yaw, pitch);
                }
                _ => {}
            }
        }
    }
}

/// 船体局部格在载具大小上限内，每轴最多占 21 位；编号不受其它船的生成次序影响。
fn seat_id(ring: [Coord; 3]) -> TurretId {
    const AXIS_MASK: u64 = (1 << 21) - 1;
    let [x, y, z] = ring.map(|axis| axis as u64 & AXIS_MASK);
    TurretId(x | y << 21 | z << 42)
}
