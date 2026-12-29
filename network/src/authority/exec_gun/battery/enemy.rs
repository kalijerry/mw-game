//! 炮战管理器面向敌舰接线的弹药、炮位发数映射、落点回收与清理辅助。

use super::{Batteries, Shooter};
use crate::authority::decks::Decks;
use mw_coord::Coord;
use mw_enemy_ship::Fall;
use mw_gun_deck::GunBlocks;
use mw_gunnery::{Ammo, Caliber, HullId, Round, TurretId};
use mw_space_store::SpaceKey;
use std::collections::BTreeMap;

const ROUNDS: [Round; 4] = [
    Round {
        caliber: Caliber::Light,
        ammo: Ammo::Ap,
    },
    Round {
        caliber: Caliber::Light,
        ammo: Ammo::He,
    },
    Round {
        caliber: Caliber::Heavy,
        ammo: Ammo::Ap,
    },
    Round {
        caliber: Caliber::Heavy,
        ammo: Ammo::He,
    },
];

impl Batteries {
    /// 让敌舰接线在推进前同步炮塔座圈表。
    pub(in crate::authority) fn sync_public(&mut self, decks: &Decks, blocks: &GunBlocks) {
        self.sync(decks, blocks);
    }

    /// 登记敌舰刚出膛的炮弹，以便结算命中与回收落点修正。
    pub(in crate::authority) fn track_enemy_shots(
        &mut self,
        key: SpaceKey,
        fired: Vec<(TurretId, mw_gunnery::ShellId)>,
    ) {
        for (_, shell) in fired {
            self.shooters.insert(shell, Shooter::Enemy(key));
        }
    }

    /// 取走上次以来已结束的敌舰弹落点。
    pub(in crate::authority) fn take_enemy_falls(&mut self) -> Vec<(SpaceKey, Fall)> {
        std::mem::take(&mut self.enemy_falls)
    }

    /// 汇总某艘敌舰当前未发射弹药（弹库 + 膛内/装填中），避免读档丢弹或重发。
    pub(in crate::authority) fn enemy_ammo(&self, key: SpaceKey) -> [u64; 4] {
        let hull = HullId(u64::from(key.0));
        let mut out = ROUNDS.map(|r| self.rules.stock(hull, r));
        if let Some(seats) = self.seats.get(&key) {
            for &id in seats.ids.values() {
                if let Some(round) = self.rules.turret(id).and_then(|t| t.chambered()) {
                    if let Some(idx) = ROUNDS.iter().position(|r| *r == round) {
                        out[idx] = out[idx].saturating_add(1);
                    }
                }
            }
        }
        out
    }

    /// 覆盖某艘敌舰弹药库里的剩余弹药数量。
    pub(in crate::authority) fn set_enemy_ammo(&mut self, key: SpaceKey, ammo: [u64; 4]) {
        let hull = HullId(u64::from(key.0));
        for (round, count) in ROUNDS.into_iter().zip(ammo) {
            let have = self.rules.stock(hull, round);
            if count > have {
                self.rules.supply(hull, round, count - have);
            }
        }
    }

    /// 把 `TurretId` 计数的射击次数换成按座圈局部坐标索引，供存档跨重启对齐。
    pub(in crate::authority) fn ring_shots_of(
        &self,
        key: SpaceKey,
        shots: &BTreeMap<TurretId, u32>,
    ) -> BTreeMap<[Coord; 3], u32> {
        let Some(seats) = self.seats.get(&key) else {
            return BTreeMap::new();
        };
        seats
            .ids
            .iter()
            .filter_map(|(&ring, id)| shots.get(id).map(|&n| (ring, n)))
            .collect()
    }

    /// 把读档后的座圈坐标发数映射回当前 `TurretId`。
    pub(in crate::authority) fn hydrate_ring_shots(
        &self,
        key: SpaceKey,
        ring_shots: &BTreeMap<[Coord; 3], u32>,
    ) -> BTreeMap<TurretId, u32> {
        let Some(seats) = self.seats.get(&key) else {
            return BTreeMap::new();
        };
        ring_shots
            .iter()
            .filter_map(|(ring, &n)| seats.ids.get(ring).map(|&id| (id, n)))
            .collect()
    }

    /// 清掉指定船只的座圈表、炮塔规则与待报落点记录。
    pub(in crate::authority) fn remove_hull(&mut self, key: SpaceKey) {
        self.seats.remove(&key);
        self.rules.remove_hull(HullId(u64::from(key.0)));
        self.ap_splashed.retain(|_, (owner, _)| *owner != key);
        self.enemy_falls.retain(|(owner, _)| *owner != key);
        self.shooters
            .retain(|_, shooter| *shooter != Shooter::Enemy(key));
    }
}
