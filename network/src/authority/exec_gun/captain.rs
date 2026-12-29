//! 敌舰的驾驶、炮塔观察和落点反馈，全部使用权威车队和舰炮状态。

mod fire;
mod scope;

use super::Batteries;
use crate::authority::state::AuthorityState;
use anyhow::{Context, Result};
use mw_enemy_ship::{Captain, Fall, OwnShip, Sight, Telegraph};
use mw_fleet::Controls;
use mw_gunnery::{Hull, ShellId, WorldPoint};
use mw_session::PlayerId;
use mw_space_store::SpaceKey;
use mw_world::Coord;
use std::collections::BTreeMap;

pub(super) use scope::can_damage;

#[derive(Clone, Copy)]
struct Engagement {
    ship: SpaceKey,
    target: Option<SpaceKey>,
    attacker: PlayerId,
}

#[derive(Default)]
pub(super) struct EnemyFire {
    flying: BTreeMap<ShellId, EnemyShot>,
    falls: BTreeMap<SpaceKey, Vec<(SpaceKey, Fall)>>,
}

struct EnemyShot {
    ship: SpaceKey,
    target: SpaceKey,
    splash: Option<WorldPoint>,
}

impl EnemyFire {
    pub(super) fn target(&self, shell: ShellId) -> Option<SpaceKey> {
        Some(self.flying.get(&shell)?.target)
    }

    pub(super) fn splash(&mut self, shell: ShellId, at: WorldPoint) {
        if let Some(shot) = self.flying.get_mut(&shell) {
            shot.splash = Some(at);
        }
    }

    pub(super) fn finish(&mut self, shell: ShellId, at: Option<WorldPoint>, hit: bool) {
        let Some(shot) = self.flying.remove(&shell) else {
            return;
        };
        if let Some(at) = at.or(shot.splash) {
            self.falls
                .entry(shot.ship)
                .or_default()
                .push((shot.target, Fall { at, hit }));
        }
    }

    /// 敌舰已经离开战场后仍追踪在飞弹，但不需留给舰长一份落点。
    pub(super) fn retain_falls(&mut self, live: impl Fn(SpaceKey) -> bool) {
        self.falls.retain(|&key, _| live(key));
    }

    fn take_falls(&mut self, engagement: Engagement) -> Vec<Fall> {
        self.falls
            .remove(&engagement.ship)
            .into_iter()
            .flatten()
            .filter_map(|(target, fall)| (Some(target) == engagement.target).then_some(fall))
            .collect()
    }
}

impl AuthorityState {
    /// 炮战和物理推进完毕后，由维度遭遇循环调用一次。
    pub(in crate::authority) fn step_enemy_captain(
        &mut self,
        key: SpaceKey,
        captain: &mut Captain,
        target: Option<SpaceKey>,
        attacker: PlayerId,
        ammo: &mut u32,
        shots: &mut BTreeMap<[Coord; 3], u32>,
    ) -> Result<()> {
        if self.world.now_ms() < captain.due_ms() {
            return Ok(());
        }
        let mut guns = std::mem::take(&mut self.dim.decks.guns);
        let controls = guns.decide(
            self,
            Engagement {
                ship: key,
                target,
                attacker,
            },
            captain,
            ammo,
            shots,
        );
        self.dim.decks.guns = guns;
        if let Some(controls) = controls {
            let yard = self.decks.yard.as_mut().context("敌舰失去所属车队")?;
            yard.fleet.control(key, controls);
        }
        Ok(())
    }
}

impl Batteries {
    /// 这条船上还有拼装完整的炮位。
    pub(in crate::authority) fn armed(&self, key: SpaceKey) -> bool {
        self.seats
            .get(&key)
            .is_some_and(|seats| !seats.ids.is_empty())
    }

    fn decide(
        &mut self,
        st: &AuthorityState,
        engagement: Engagement,
        captain: &mut Captain,
        ammo: &mut u32,
        shots: &mut BTreeMap<[Coord; 3], u32>,
    ) -> Option<Controls> {
        let fleet = &st.decks.yard.as_ref()?.fleet;
        fleet.core(engagement.ship)?;
        let status = fleet.status(engagement.ship)?;
        let step = self.rules.step();
        let hull = self.hull(&st.decks, engagement.ship, step)?;
        let pose = hull.pose(step);
        let target = engagement.target.filter(|&key| key != engagement.ship);
        let contact = target
            .and_then(|key| scope::contact(fleet, key))
            .filter(|contact| scope::allowed(st, engagement.attacker, contact.pose.at));
        let turrets = fire::Seats::new(self, engagement.ship, *ammo);
        let guns = turrets.observations();
        let falls = self.enemy.take_falls(engagement);
        let sight = Sight {
            now_ms: st.world.now_ms(),
            own: OwnShip {
                pose,
                condition: mw_enemy_ship::Condition {
                    flooding: f64::from(status.flood),
                    mobility: f64::from((1.0 - status.flood).clamp(0.0, 1.0)),
                    ..mw_enemy_ship::Condition::default()
                },
                guns: &guns,
            },
            target: contact,
            falls: &falls,
        };
        turrets.bind(captain, shots);
        let orders = captain.decide(&sight)?;
        if let Some(target) = target.filter(|_| contact.is_some()) {
            turrets.execute(
                self,
                st,
                &hull,
                (engagement, target),
                orders.guns,
                (ammo, shots),
            );
        }
        captain.memory.shots.clear();
        // 没有可见对手时停住，避免舰船自行驶离战场或玩家模拟范围。
        if contact.is_none() || orders.telegraph == Telegraph::Stop {
            return Some(Controls::default());
        }
        Some(Controls {
            // 小艇近距离交战时限速，给炮塔留下跟随目标的时间。
            throttle: orders.telegraph.throttle() * 0.08,
            steer: orders.rudder,
            brake: false,
            manned: true,
            ..Controls::default()
        })
    }
}
