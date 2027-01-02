//! 击沉敌舰的打捞交接：残骸物料先进入存档队列，有容量后再一次性生成普通掉落物。

use super::EnemyShips;
use crate::authority::death_scatter::{table_index, DROP_CAP};
use crate::authority::decks::journal::{encode_deltas, Delta, DECKS_DOMAIN};
use crate::authority::exec_throw::spawn_line;
use crate::authority::handoff::Ledger;
use crate::authority::handoff_hook::Part;
use crate::authority::state::{qualify, AuthorityState};
use crate::authority::writers;
use anyhow::Result;
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_runtime::action::ResKey;
use mw_save::{Reader, Writer};
use mw_session::{Digest, OpId, PlayerId};
use mw_space_store::SpaceKey;

pub(in crate::authority::decks) type Sector = (Coord, Coord);

/// 各遭遇档位的打捞物料，以底座的船板和舰炮部件为材料。
const CARGO: [[(&str, u32); 3]; 3] = [
    [
        ("steel_hull_riveted", 12),
        ("gun_barrel", 2),
        ("gun_loader", 1),
    ],
    [
        ("steel_hull_welded", 20),
        ("gun_barrel", 4),
        ("gun_ring_heavy", 1),
    ],
    [
        ("steel_hull_welded", 32),
        ("gun_barrel", 6),
        ("gun_ring_heavy", 2),
    ],
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::authority::decks) struct Wreck {
    pub(super) sector: Sector,
    at: [Coord; 3],
    tier: u8,
}

impl Wreck {
    pub(in crate::authority::decks) fn write(self, w: &mut Writer) {
        let (x, z) = self.sector;
        w.coords([x, 0, z]).coords(self.at).u8(self.tier);
    }

    pub(in crate::authority::decks) fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        let [x, _, z] = r.coords()?;
        let at = r.coords()?;
        let tier = r.u8()?;
        Ok(Self {
            sector: (x, z),
            at,
            tier,
        })
    }

    fn payload(self, st: &AuthorityState) -> Option<Vec<u8>> {
        let naval = crate::authority::pack_wire::naval::active(st);
        let cargo = if naval {
            mw_packs::naval::data::salvage_cargo(self.tier)
        } else {
            &CARGO[usize::from(self.tier).min(CARGO.len() - 1)]
        };
        let at = self.at.map(|c| c as f64 + 0.5);
        let lines: Vec<_> = cargo
            .iter()
            .copied()
            .map(|(key, count)| {
                let item = table_index(st, &ResKey::plain(key))?;
                Some(spawn_line(st, None, (at, [0.0; 3]), (item, count, 0)))
            })
            .collect::<Option<_>>()?;
        Some(lines.join("\n").into_bytes())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::authority::decks) enum Change {
    Queue(SpaceKey, Wreck),
    Release(Sector),
}

impl EnemyShips {
    pub(in crate::authority::decks) fn apply_salvage(&mut self, change: Change) {
        match change {
            Change::Queue(key, wreck) => {
                if let Some(ship) = self.ships.get_mut(&key) {
                    if ship.encounter_sector == Some(wreck.sector) {
                        ship.encounter_sector = None;
                        ship.abandoned = true;
                    }
                }
                self.seen_sectors.insert(wreck.sector);
                self.pending_salvage.entry(wreck.sector).or_insert(wreck);
            }
            Change::Release(sector) => {
                self.pending_salvage.remove(&sector);
            }
        }
    }
}

impl AuthorityState {
    /// 捕获有打捞物料的敌舰的舷外位置，在本拍物理或炮击可能移除船体前调用。
    pub(in crate::authority::decks) fn wreck_candidates(
        &self,
        abandoned_only: bool,
    ) -> Vec<(SpaceKey, Wreck)> {
        let Some(yard) = self.decks.yard.as_ref() else {
            return Vec::new();
        };
        self.decks
            .enemies
            .ships
            .iter()
            .filter(|(_, ship)| !abandoned_only || ship.abandoned)
            .filter_map(|(&key, ship)| {
                let sector = ship.encounter_sector?;
                let pose = yard.fleet.pose(key)?;
                let (lo, hi) = yard.fleet.bounds(key)?;
                let mid_z = (f64::from(lo[2]) + f64::from(hi[2])) * 0.5;
                let side = pose.point_out([f64::from(hi[0]) + 2.0, 0.0, mid_z]);
                let at = side.map(|c| c.floor() as Coord);
                Some((
                    key,
                    Wreck {
                        sector,
                        at,
                        tier: ship.tier,
                    },
                ))
            })
            .collect()
    }

    /// 即刻解体的敌舰随同车队的移除记录转入打捞队列。
    pub(in crate::authority::decks) fn stage_destroyed_wrecks(
        &mut self,
        candidates: Vec<(SpaceKey, Wreck)>,
    ) {
        let decks = &mut self.decks;
        let spaces = &decks.spaces;
        decks.pending.extend(
            candidates
                .into_iter()
                .filter(|(key, _)| spaces.get(*key).is_none())
                .map(|(key, wreck)| Delta::Salvage(Change::Queue(key, wreck))),
        );
    }

    pub(in crate::authority) fn step_wreck_salvage(&mut self) -> Result<()> {
        let wrecks = self.wreck_candidates(true);
        if !wrecks.is_empty() {
            self.decks.pending.extend(
                wrecks
                    .into_iter()
                    .map(|(key, wreck)| Delta::Salvage(Change::Queue(key, wreck))),
            );
            self.commit_decks(None, &Default::default(), Vec::new())?;
        }
        if self.decks.enemies.pending_salvage.is_empty() || !self.catalog.explicit_items {
            return Ok(());
        }
        let Some((_, drops)) = self.world.snapshot_of::<DropsSnapshot>(DROPS_ID) else {
            return Ok(());
        };
        let per_wreck = if crate::authority::pack_wire::naval::active(self) {
            mw_packs::naval::data::salvage_cargo(0).len()
        } else {
            CARGO[0].len()
        };
        let room = DROP_CAP.saturating_sub(drops.drop_count) / per_wreck;
        let pending: Vec<_> = self
            .decks
            .enemies
            .pending_salvage
            .values()
            .copied()
            .filter_map(|wreck| Some((wreck, wreck.payload(self)?)))
            .take(room)
            .collect();
        for (wreck, payload) in pending {
            self.release_wreck(wreck, payload)?;
        }
        Ok(())
    }

    /// 队列项与掉落物同属一条交接日志，提交失败时保留队列项。
    fn release_wreck(&mut self, wreck: Wreck, payload: Vec<u8>) -> Result<()> {
        let change = Change::Release(wreck.sector);
        let pre = self.decks.rev;
        let deck_part = Part {
            name: qualify(DECKS_DOMAIN, &self.route.cur_dim),
            pre,
            post: pre + 1,
            stage: encode_deltas(&[Delta::Salvage(change)]),
        };
        let (writer, op, drop_rev, drop_part) =
            self.drops_evacuate_part(writers::NAVAL_SALVAGE, None, &payload);
        let now = self.world.now_ms();
        let who = (PlayerId(writer), OpId(op), now, Digest(0));
        let logged = self.log_parts(
            Ledger::Server,
            who,
            Handoff::None,
            vec![deck_part, drop_part],
            &[],
        )?;
        if let Err(e) = self.submit_drops_part((writer, op, drop_rev), payload) {
            self.void_logged(logged, who.0, who.1, now);
            return Err(e);
        }
        self.decks.rev = pre + 1;
        self.decks.enemies.apply_salvage(change);
        crate::authority::pack_wire::naval::record_wreck_salvage(self, wreck.tier);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
