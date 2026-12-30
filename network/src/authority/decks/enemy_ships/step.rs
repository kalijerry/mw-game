//! 每拍推进敌舰的遭遇生成、索敌、舰长决策、炮令下发与舵机油门。

use super::{blueprints, condition, encounter, spawn, EnemyShipSpec, EnemyShipView};
use crate::authority::exec_gun::Batteries;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_enemy_ship::{Contact, Gun, OwnShip, Phase, Sight, Telegraph};
use mw_fleet::{Controls, SpaceKey};
use mw_gun_deck::{CraftHull, GunBlocks};
use mw_gunnery::{Ammo, HullId, Round};
use mw_world::BlockRegistry;

/// 敌舰发现并索敌玩家船只的水平距离上限（格）。
const SIGHT_RANGE: f64 = 384.0;

fn phase_name(phase: Phase) -> &'static str {
    match phase {
        Phase::Patrol => "patrol",
        Phase::Approach => "approach",
        Phase::Engage => "engage",
        Phase::Withdraw => "withdraw",
        Phase::Abandon => "abandon",
    }
}

fn target_contact(st: &AuthorityState, own_at: [f64; 3]) -> Option<Contact> {
    let yard = st.decks.yard.as_ref()?;
    let mut best: Option<(f64, Contact)> = None;
    for (player, _) in st.online_feet() {
        let key = yard.driven_by(player).or_else(|| {
            let a = st.aboard(player)?;
            let k = SpaceKey(a.space);
            (!st.decks.enemies.contains(k) && st.decks.has_space(k)).then_some(k)
        });
        let Some(key) = key else { continue };
        let (Some(pose), Some(bounds)) = (yard.fleet.pose(key), yard.fleet.bounds(key)) else {
            continue;
        };
        let dist = (pose.at[0] - own_at[0]).hypot(pose.at[2] - own_at[2]);
        if dist <= SIGHT_RANGE && best.is_none_or(|(d, _)| dist < d) {
            best = Some((dist, Contact { pose, bounds }));
        }
    }
    best.map(|(_, c)| c)
}

fn gun_views(guns: &Batteries, key: SpaceKey) -> Vec<Gun> {
    let Some(seats) = guns.seats.get(&key) else {
        return Vec::new();
    };
    let hull_id = HullId(u64::from(key.0));
    seats
        .ids
        .values()
        .filter_map(|&id| {
            let turret = *guns.rules.turret(id)?;
            let caliber = turret.mount.caliber();
            Some(Gun {
                id,
                turret,
                ap: guns.rules.stock(
                    hull_id,
                    Round {
                        caliber,
                        ammo: Ammo::Ap,
                    },
                ),
                he: guns.rules.stock(
                    hull_id,
                    Round {
                        caliber,
                        ammo: Ammo::He,
                    },
                ),
            })
        })
        .collect()
}

fn collect_encounters(
    st: &mut AuthorityState,
    now: u64,
    blocks: &impl BlockRegistry,
) -> Result<()> {
    if now < st.decks.enemies.next_check_ms {
        return Ok(());
    }
    st.decks.enemies.next_check_ms = now.saturating_add(encounter::CHECK_EVERY_MS);
    let enemies = &st.decks.enemies;
    if enemies.active_count() >= encounter::MAX_ACTIVE
        || enemies.seen_sectors.len() >= super::wire::MAX_SECTORS
    {
        return Ok(());
    }
    let Some(yard) = st.decks.yard.as_ref() else {
        return Ok(());
    };
    let mut pick = None;
    for (player, _) in st.online_feet() {
        let Some(key) = yard.driven_by(player) else {
            continue;
        };
        let Some(pose) = yard.fleet.pose(key) else {
            continue;
        };
        let dist = pose.at[0].hypot(pose.at[2]);
        let sector = encounter::sector_of(pose.at[0].floor() as Coord, pose.at[2].floor() as Coord);
        if st.decks.enemies.seen_sectors.contains(&sector) {
            continue;
        }
        let Some(plan) = encounter::plan(st.server.world_seed, sector, dist) else {
            continue;
        };
        let ahead = pose.way_out([0.0, 0.0, -1.0]);
        pick = Some((pose.at, ahead, plan));
        break;
    }
    let Some((from, ahead, plan)) = pick else {
        return Ok(());
    };
    let Some(bp) = blueprints::lookup(plan.blueprint) else {
        return Ok(());
    };
    let origin = {
        let (_, terrain) = st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?;
        encounter::find_open_water(terrain, blocks, from, ahead, bp.half_x, bp.half_z)
    };
    let Some(origin) = origin else {
        return Ok(());
    };
    st.decks.enemies.seen_sectors.insert(plan.sector);
    let heading = encounter::heading_toward(origin, from);
    let spec = EnemyShipSpec::new(plan.blueprint, heading, plan.seed);
    let _ = spawn::spawn_enemy_ship(st, origin, spec, Some(plan.sector))?;
    Ok(())
}

impl AuthorityState {
    /// 推进本维度全部敌舰的索敌、舰长决策、车钟舵角与出海遭遇生成。
    pub(in crate::authority) fn step_enemy_ships(&mut self) -> Result<()> {
        self.decks.prune_enemies();
        let falls = self.decks.guns.take_enemy_falls();
        for (key, fall) in falls {
            if let Some(ship) = self.decks.enemies.ships.get_mut(&key) {
                ship.falls.push(fall);
            }
        }
        let now = self.world.now_ms();
        let need_check = now >= self.decks.enemies.next_check_ms;
        if self.decks.enemies.ships.is_empty() && !need_check {
            return Ok(());
        }
        let blocks = self.deck_blocks()?;
        if !self.decks.enemies.ships.is_empty() || self.decks.any_craft() {
            self.dim.decks.ready(&self.catalog.block_names)?;
        }
        if need_check && self.decks.any_craft() {
            collect_encounters(self, now, &*blocks)?;
        }
        if self.decks.enemies.ships.is_empty() {
            return Ok(());
        }
        if let Some(parts) = GunBlocks::read(&*blocks) {
            let mut guns = std::mem::take(&mut self.decks.guns);
            guns.sync_public(&self.decks, &parts);
            self.decks.guns = guns;
        }
        let keys: Vec<_> = self.decks.enemies.ships.keys().copied().collect();
        for key in keys {
            step_one(self, key, now);
        }
        Ok(())
    }

    pub(in crate::authority) fn enemy_ship_views(&self) -> Vec<EnemyShipView> {
        let Some(yard) = self.decks.yard.as_ref() else {
            return Vec::new();
        };
        self.decks
            .enemies
            .ships
            .iter()
            .filter_map(|(&key, s)| {
                let pose = yard.fleet.pose(key)?;
                let (_, space) = self.decks.craft(key)?;
                let bp = blueprints::lookup(&s.blueprint)?;
                let cond =
                    condition::measure(&yard.fleet, &yard.catalog, key, space, &bp, s.abandoned);
                let ammo = if s.ammo_loaded {
                    self.decks.guns.enemy_ammo(key)
                } else {
                    s.ammo
                };
                Some(EnemyShipView {
                    key: key.0,
                    blueprint: s.blueprint.clone(),
                    tier: s.tier,
                    phase: phase_name(s.captain.memory.phase),
                    abandoned: s.abandoned,
                    pos: pose.at,
                    flooding: cond.flooding,
                    mobility: cond.mobility,
                    ammo,
                })
            })
            .collect()
    }
}

fn step_one(st: &mut AuthorityState, key: SpaceKey, now: u64) {
    let target = st
        .decks
        .yard
        .as_ref()
        .and_then(|y| y.fleet.pose(key))
        .and_then(|p| target_contact(st, p.at));
    let decks = &mut st.dim.decks;
    let Some(ship) = decks.enemies.ships.get_mut(&key) else {
        return;
    };
    if !ship.ammo_loaded {
        decks.guns.set_enemy_ammo(key, ship.ammo);
        ship.ammo_loaded = true;
    }
    if !ship.shots_hydrated {
        ship.captain.memory.shots = decks.guns.hydrate_ring_shots(key, &ship.ring_shots);
        ship.shots_hydrated = true;
    }
    let Some(bp) = blueprints::lookup(&ship.blueprint) else {
        return;
    };
    let Some(yard) = decks.yard.as_ref() else {
        return;
    };
    let (Some(pose), Some(space)) = (yard.fleet.pose(key), decks.spaces.get(key)) else {
        return;
    };
    let cond = condition::measure(&yard.fleet, &yard.catalog, key, space, &bp, ship.abandoned);
    let core_alive = yard.fleet.core(key).is_some();
    if ship.abandoned || !core_alive || cond.flooding >= 0.85 {
        ship.abandoned = true;
        ship.captain.memory.phase = Phase::Abandon;
        ship.telegraph = Telegraph::Stop;
        ship.rudder = 0.0;
        if let Some(yard) = decks.yard.as_mut() {
            yard.fleet.control(key, Controls::default());
        }
        return;
    }
    let views = gun_views(&decks.guns, key);
    let sight = Sight {
        now_ms: now,
        own: OwnShip {
            pose,
            condition: cond,
            guns: &views,
        },
        target,
        falls: &ship.falls,
    };
    if let Some(orders) = ship.captain.decide(&sight) {
        ship.falls.clear();
        let step = decks.guns.rules.step();
        let fired = decks
            .yard
            .as_ref()
            .zip(decks.spaces.get(key))
            .and_then(|(y, s)| {
                let bounds = y.fleet.bounds(key)?;
                let hull = CraftHull::cached(u64::from(key.0), s, pose, step, bounds);
                Some(orders.man_guns(&mut decks.guns.rules, &hull))
            });
        if let Some(fired) = fired {
            decks.guns.track_enemy_shots(key, fired);
        }
        ship.telegraph = orders.telegraph;
        ship.rudder = orders.rudder;
        ship.ammo = decks.guns.enemy_ammo(key);
        ship.ring_shots = decks.guns.ring_shots_of(key, &ship.captain.memory.shots);
    }
    let throttle = ship.telegraph.throttle();
    let steer = ship.rudder;
    if let Some(yard) = decks.yard.as_mut() {
        yard.fleet.control(
            key,
            Controls {
                throttle,
                steer,
                lift: 0.0,
                brake: false,
                manned: true,
            },
        );
    }
}
