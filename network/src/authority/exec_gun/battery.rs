//! 一维度一份炮战状态。船仍在航时只为改过方块的船重新认炮，保留未改动的炮位。

use crate::authority::decks::{Decks, Land as Map};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_enemy_ship::Fall;
use mw_gun_deck::{hull_damage, turrets, CraftHull, GunBlocks, Land, Strike};
use mw_gunnery::{
    Ammo, Event, Gunnery, Hull, HullId, ShellId, ShellImpact, TurretId, WorldPoint, STEP_HZ,
};
use mw_session::PlayerId;
use mw_space_store::SpaceKey;
use mw_world::{BlockPos, Coord};
use std::collections::{BTreeMap, VecDeque};
mod enemy;
mod salvo;

/// 炮弹的发射方：玩家或敌舰。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) enum Shooter {
    Player(PlayerId),
    Enemy(SpaceKey),
}

#[derive(Default)]
pub(in crate::authority) struct Batteries {
    pub(in crate::authority) rules: Gunnery,
    pub(super) shooters: BTreeMap<ShellId, Shooter>,
    pub(super) events: VecDeque<Strike>,
    pub(in crate::authority) seats: BTreeMap<SpaceKey, Seats>,
    pub(in crate::authority) salvo: salvo::Salvo,
    ap_splashed: BTreeMap<ShellId, (SpaceKey, WorldPoint)>,
    enemy_falls: Vec<(SpaceKey, Fall)>,
    next: u64,
    epoch: Option<u64>,
}

#[derive(Default)]
pub(in crate::authority) struct Seats {
    revision: u64,
    pub(in crate::authority) ids: BTreeMap<[Coord; 3], TurretId>,
}

impl Batteries {
    pub(super) fn find(&self, key: SpaceKey, ring: [Coord; 3]) -> Option<TurretId> {
        self.seats.get(&key)?.ids.get(&ring).copied()
    }

    pub(super) fn hull<'a>(
        &self,
        decks: &'a Decks,
        key: SpaceKey,
        step: u64,
    ) -> Option<CraftHull<'a>> {
        let fleet = &decks.yard.as_ref()?.fleet;
        fleet.status(key)?;
        let (_, space) = decks.craft(key)?;
        Some(CraftHull::cached(
            u64::from(key.0),
            space,
            fleet.pose(key)?,
            step,
            fleet.bounds(key)?,
        ))
    }

    fn sync(&mut self, decks: &Decks, blocks: &GunBlocks) {
        self.seats.retain(|&key, _| {
            if decks.craft(key).is_some() {
                return true;
            }
            self.rules.remove_hull(HullId(u64::from(key.0)));
            false
        });
        let Some(yard) = &decks.yard else { return };
        for key in yard.fleet.keys() {
            let Some((revision, space)) = decks.craft(key) else {
                continue;
            };
            if self.seats.get(&key).is_some_and(|s| s.revision == revision) {
                continue;
            }
            let mut old = self.seats.remove(&key).unwrap_or_default();
            let mut ids = BTreeMap::new();
            for seat in turrets(space, blocks, BlockPos::new(0, 0, 0)) {
                let p = seat.ring;
                let ring = [p.x, p.y, p.z];
                let kept = old
                    .ids
                    .get(&ring)
                    .filter(|&&id| self.rules.turret(id).is_some_and(|t| t.mount == seat.mount));
                let id = if let Some(&id) = kept {
                    old.ids.remove(&ring);
                    id
                } else {
                    self.next += 1;
                    let id = TurretId(self.next);
                    self.rules
                        .add_turret(id, HullId(u64::from(key.0)), seat.mount)
                        .expect("炮位编号单调递增");
                    id
                };
                ids.insert(ring, id);
            }
            for id in old.ids.into_values() {
                let _ = self.rules.remove_turret(id);
            }
            self.seats.insert(key, Seats { revision, ids });
        }
    }

    fn advance(
        &mut self,
        st: &AuthorityState,
        blocks: &impl mw_world::BlockRegistry,
    ) -> Result<Vec<Damage>> {
        let now = st.world.now_ms();
        let ms = now.saturating_sub(*self.epoch.get_or_insert(now));
        let step = (u128::from(ms) * u128::from(STEP_HZ) / 1000) as u64;
        if step <= self.rules.step() {
            return Ok(Vec::new());
        }
        let (_, terrain) = st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("缺少舰炮地形")?;
        let land = Land {
            world: &Map(terrain),
            registry: blocks,
        };
        // 车队已推进到本拍末，用这一时刻标定姿态，命中测试向前回推本拍内的平移。
        let hulls: Vec<_> = self
            .seats
            .keys()
            .filter(|_| !self.shooters.is_empty())
            .filter_map(|&key| self.hull(&st.decks, key, step))
            .collect();
        let refs: Vec<_> = hulls.iter().map(|h| h as &dyn Hull).collect();
        let mut damage = Vec::new();
        for event in self.rules.advance_to(ms, &land, &refs) {
            let (shell, at, kind, space) = match event {
                Event::Loaded { .. } => continue,
                Event::Sunk { shell } | Event::Expired { shell } => {
                    self.shooters.remove(&shell);
                    if let Some((owner, at)) = self.ap_splashed.remove(&shell) {
                        self.enemy_falls.push((owner, Fall { at, hit: false }));
                    }
                    continue;
                }
                Event::Ground { shell, at, .. } => {
                    self.ap_splashed.remove(&shell);
                    if let Some(Shooter::Enemy(owner)) = self.shooters.remove(&shell) {
                        self.enemy_falls.push((owner, Fall { at, hit: false }));
                    }
                    (shell, at, 1, 0)
                }
                Event::Splash { shell, at, round } => {
                    if round.ammo == Ammo::He {
                        if let Some(Shooter::Enemy(owner)) = self.shooters.remove(&shell) {
                            self.enemy_falls.push((owner, Fall { at, hit: false }));
                        }
                    } else if let Some(Shooter::Enemy(owner)) = self.shooters.get(&shell).copied() {
                        // 穿甲弹入水后仍可能命中水下船壳，先暂存落水点以免过早误报脱靶。
                        self.ap_splashed.entry(shell).or_insert((owner, at));
                    }
                    (shell, at, 0, 0)
                }
                Event::Hit {
                    shell,
                    hull,
                    at,
                    cell,
                    impact,
                    ..
                } => {
                    let key = SpaceKey(hull.0 as u32);
                    self.ap_splashed.remove(&shell);
                    if let (Some(shooter), Some(target), Some(yard), Some((_, space))) = (
                        self.shooters.remove(&shell),
                        hulls.iter().find(|h| h.id() == hull),
                        &st.decks.yard,
                        st.decks.craft(key),
                    ) {
                        if let Shooter::Enemy(owner) = shooter {
                            self.enemy_falls.push((
                                owner,
                                Fall {
                                    at,
                                    hit: key != owner,
                                },
                            ));
                        }
                        if shooter != Shooter::Enemy(key) {
                            // 与车队装甲拓扑用同一张表，包含钢板铺设方向的所有状态。
                            let hit = hull_damage(target, cell, impact, |p| {
                                yard.catalog.hull_plate(space.get(target.cell(p))).is_some()
                            });
                            damage.push(Damage {
                                key,
                                plate: hit.plate.map(|(p, load)| (target.cell(p), load)),
                                cells: hit.debris.into_iter().map(|p| target.cell(p)).collect(),
                                shooter,
                            });
                        }
                    }
                    (shell, at, 2, key.0)
                }
            };
            self.events.push_back(Strike {
                id: shell.0,
                step,
                at: at.from_origin([0.0; 3]),
                kind,
                space,
            });
        }
        while self.events.len() > 512
            || self
                .events
                .front()
                .is_some_and(|e| step - e.step > 3 * u64::from(STEP_HZ))
        {
            self.events.pop_front();
        }
        Ok(damage)
    }
}

struct Damage {
    key: SpaceKey,
    plate: Option<(BlockPos, ShellImpact)>,
    cells: Vec<BlockPos>,
    shooter: Shooter,
}

impl AuthorityState {
    pub(in crate::authority) fn step_guns(&mut self) -> Result<()> {
        self.decks.prune_enemies();
        if self.decks.yard.is_none() {
            self.decks.guns.salvo = salvo::Salvo::default();
        }
        if self.decks.yard.is_none()
            && self.decks.guns.seats.is_empty()
            && self.decks.guns.shooters.is_empty()
            && self.decks.guns.events.is_empty()
        {
            return Ok(());
        }
        let blocks = self.deck_blocks()?;
        let Some(parts) = GunBlocks::read(&*blocks) else {
            return Ok(());
        };
        let mut guns = std::mem::take(&mut self.decks.guns);
        guns.sync(&self.decks, &parts);
        let changes = guns.advance(self, &*blocks);
        self.decks.guns = guns;
        let hits = changes?;
        // 这批命中查的是同一份船体。先处理所有碎块，避免后续穿孔把已排队的钢板拆到另一艘船。
        let mut pieces = BTreeMap::new();
        for hit in &hits {
            if !hit.cells.is_empty() {
                let fragments = pieces.entry(hit.key).or_insert_with(|| vec![hit.key]);
                self.break_hull(fragments, &hit.cells, hit.shooter)?;
            }
        }
        for hit in hits {
            if let Some((p, load)) = hit.plate {
                let fragments = pieces
                    .get(&hit.key)
                    .map_or(std::slice::from_ref(&hit.key), Vec::as_slice);
                self.queue_plate(fragments, p, load, hit.shooter);
            }
        }
        Ok(())
    }
}
