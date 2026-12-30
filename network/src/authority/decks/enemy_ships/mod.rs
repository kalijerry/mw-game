//! 敌舰进世界接线：把 `mw-enemy-ship` 规则接到车队物理、舰炮、遭遇生成与存档。

pub(in crate::authority) mod blueprints;
mod condition;
pub(in crate::authority) mod encounter;
pub(super) mod salvage;
mod spawn;
mod step;
mod wire;

pub(in crate::authority) use spawn::{scrap_in_rect, spawn_enemy_ship};

use crate::authority::decks::Decks;
use crate::authority::exec_gun::Batteries;
use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_enemy_ship::{Captain, Fall, Profile, Skill, Style, Telegraph};
use mw_save::StateStore;
use mw_space_store::SpaceKey;
use std::collections::{BTreeMap, BTreeSet};

/// 敌舰与已触发海域扇区的存档域名。
pub(in crate::authority) const ENEMY_DOMAIN: &str = "enemy_ships";

/// 生成敌舰时的可选参数（供场景布景与功能试玩调用）。
#[derive(Clone, Debug)]
pub struct EnemyShipSpec {
    /// 蓝图标识（见 [`blueprints::BLUEPRINT_IDS`]）。
    pub blueprint: String,
    /// 船首朝向：0 北 (`-z`)、1 东 (`+x`)、2 南 (`+z`)、3 西 (`-x`)。
    pub heading: u8,
    /// 决定误差、蛇形相位与开火节奏的种子。
    pub seed: u64,
    /// 难度覆盖（0 新手、1 熟练、2 老手）；`None` 用蓝图默认值。
    pub skill: Option<u8>,
    /// 打法覆盖（0 战列、1 突击、2 游击）；`None` 用蓝图默认值。
    pub style: Option<u8>,
    /// 难度档位标签；`None` 用蓝图默认值。
    pub tier: Option<u8>,
}

impl EnemyShipSpec {
    /// 按蓝图默认难度和打法构造参数。
    #[must_use]
    pub fn new(blueprint: impl Into<String>, heading: u8, seed: u64) -> Self {
        Self {
            blueprint: blueprint.into(),
            heading: heading % 4,
            seed,
            skill: None,
            style: None,
            tier: None,
        }
    }

    pub(super) fn resolve_profile(&self, default: Profile) -> Result<Profile> {
        let skill = match self.skill {
            None => default.skill,
            Some(0) => Skill::Recruit,
            Some(1) => Skill::Regular,
            Some(2) => Skill::Veteran,
            Some(v) => return Err(anyhow!("未知敌舰难度：{v}")),
        };
        let style = match self.style {
            None => default.style,
            Some(0) => Style::Line,
            Some(1) => Style::Charger,
            Some(2) => Style::Skirmisher,
            Some(v) => return Err(anyhow!("未知敌舰打法：{v}")),
        };
        Ok(Profile { skill, style })
    }
}

/// 场景读取单艘敌舰状态时的轻量视图。
#[derive(Clone, Debug, PartialEq)]
pub struct EnemyShipView {
    /// 对应载具空间编号。
    pub key: u32,
    /// 蓝图标识。
    pub blueprint: String,
    /// 难度档位。
    pub tier: u8,
    /// 当前阶段名（`patrol`/`approach`/`engage`/`withdraw`/`abandon`）。
    pub phase: &'static str,
    /// 是否已弃船/沉没。
    pub abandoned: bool,
    /// 世界位置。
    pub pos: [f64; 3],
    /// 进水比例（0..=1）。
    pub flooding: f64,
    /// 剩余动力（0..=1）。
    pub mobility: f64,
    /// 剩余弹药：`[light_ap, light_he, heavy_ap, heavy_he]`。
    pub ammo: [u64; 4],
}

pub(in crate::authority) struct EnemyShip {
    pub(super) blueprint: String,
    pub(super) tier: u8,
    pub(super) encounter_sector: Option<(Coord, Coord)>,
    pub(super) captain: Captain,
    pub(super) abandoned: bool,
    pub(super) telegraph: Telegraph,
    pub(super) rudder: f32,
    pub(super) ammo: [u64; 4],
    pub(super) ring_shots: BTreeMap<[Coord; 3], u32>,
    pub(super) falls: Vec<Fall>,
    pub(super) ammo_loaded: bool,
    pub(super) shots_hydrated: bool,
}

/// 单维度的全部敌舰与已触发海域扇区。
#[derive(Default)]
pub(in crate::authority) struct EnemyShips {
    pub(super) ships: BTreeMap<SpaceKey, EnemyShip>,
    pub(super) seen_sectors: BTreeSet<(Coord, Coord)>,
    pub(super) next_check_ms: u64,
    pending_salvage: BTreeMap<(Coord, Coord), salvage::Wreck>,
}

impl EnemyShips {
    pub(in crate::authority) fn open(store: &mut dyn StateStore) -> Result<Self> {
        let Some(bytes) = store.read_state(ENEMY_DOMAIN)? else {
            return Ok(Self::default());
        };
        wire::decode(&bytes).map_err(|e| anyhow!("{ENEMY_DOMAIN}: {e}"))
    }

    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        if self.ships.is_empty()
            && self.seen_sectors.is_empty()
            && self.next_check_ms == 0
            && self.pending_salvage.is_empty()
        {
            return Ok(());
        }
        store.write_state(ENEMY_DOMAIN, &wire::encode(self))?;
        Ok(())
    }

    pub(in crate::authority) fn contains(&self, key: SpaceKey) -> bool {
        self.ships.contains_key(&key)
    }

    pub(in crate::authority) fn retain_present(
        &mut self,
        keep: impl Fn(SpaceKey) -> bool,
    ) -> Vec<SpaceKey> {
        let dead: Vec<_> = self.ships.keys().copied().filter(|&k| !keep(k)).collect();
        for &k in &dead {
            self.ships.remove(&k);
        }
        dead
    }

    pub(in crate::authority) fn sync_before_save(&mut self, guns: &Batteries) {
        for (&key, ship) in &mut self.ships {
            if ship.ammo_loaded {
                ship.ammo = guns.enemy_ammo(key);
            }
            if ship.shots_hydrated {
                ship.ring_shots = guns.ring_shots_of(key, &ship.captain.memory.shots);
            }
        }
    }

    pub(super) fn active_count(&self) -> usize {
        self.ships.values().filter(|s| !s.abandoned).count()
    }
}

impl Decks {
    /// 清掉已从附着空间移除（包括重来台 `scrap_craft` 或沉没解体）的敌舰与炮位记录。
    pub(in crate::authority) fn prune_enemies(&mut self) {
        let spaces = &self.spaces;
        let dead = self.enemies.retain_present(|k| spaces.get(k).is_some());
        for key in dead {
            self.guns.remove_hull(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_enemy_ship::{Memory, Phase};

    #[test]
    fn wire_round_trip_preserves_captain_memory_and_sectors() {
        let mut state = EnemyShips {
            next_check_ms: 4000,
            seen_sectors: BTreeSet::from([(0, 1), (-2, 5)]),
            ships: BTreeMap::new(),
            pending_salvage: BTreeMap::new(),
        };
        let key = SpaceKey(7);
        state.ships.insert(
            key,
            EnemyShip {
                blueprint: "iron_gunboat".into(),
                tier: 1,
                encounter_sector: Some((0, 1)),
                captain: Captain {
                    seed: 42,
                    profile: Profile {
                        skill: Skill::Regular,
                        style: Style::Line,
                    },
                    memory: Memory {
                        due_ms: 1500,
                        phase: Phase::Engage,
                        side: -1.0,
                        bias: [120.0, -40.0],
                        correction: [50.0, 15.0],
                        engagements: 2,
                        jinks: 1,
                        target_velocity: Some([1.5, 0.0, -3.0]),
                        shots: BTreeMap::new(),
                        salvo_since: Some(1000),
                    },
                },
                abandoned: false,
                telegraph: Telegraph::Half,
                rudder: 0.25,
                ammo: [12, 30, 0, 0],
                ring_shots: BTreeMap::from([([0, 2, -4], 5)]),
                falls: vec![Fall {
                    at: mw_gunnery::WorldPoint {
                        cell: [10_000_000_000, 62, -12],
                        off: [0.25, 0.0, 0.75],
                    },
                    hit: true,
                }],
                ammo_loaded: true,
                shots_hydrated: true,
            },
        );
        let mut bytes = wire::encode(&state);
        let got = wire::decode(&bytes).unwrap();
        assert_eq!(got.next_check_ms, 4000);
        assert_eq!(got.seen_sectors, state.seen_sectors);
        let s = &got.ships[&key];
        assert_eq!(s.blueprint, "iron_gunboat");
        assert_eq!(s.ammo, [12, 30, 0, 0]);
        assert_eq!(s.ring_shots.get(&[0, 2, -4]), Some(&5));
        assert_eq!(s.captain.memory.phase, Phase::Engage);
        assert_eq!(s.captain.memory.target_velocity, Some([1.5, 0.0, -3.0]));
        assert_eq!(s.falls.len(), 1);
        assert!(s.falls[0].hit);
        bytes.push(0);
        assert!(wire::decode(&bytes).is_err());
    }

    #[test]
    fn encounter_plan_is_deterministic_respects_safe_zone_and_scales_tier() {
        assert!(encounter::plan(7, (0, 0), 100.0).is_none());
        let mut saw = [false; 3];
        for sx in 1..40 {
            let p0 = encounter::plan(19, (sx, 0), 250.0);
            assert_eq!(p0, encounter::plan(19, (sx, 0), 250.0));
            if let Some(p) = p0 {
                saw[0] |= p.tier == 0 && p.blueprint == "patrol_sloop";
            }
            if let Some(p) = encounter::plan(19, (sx, 0), 600.0) {
                saw[1] |= p.tier == 1 && p.blueprint == "iron_gunboat";
            }
            if let Some(p) = encounter::plan(19, (sx, 0), 1200.0) {
                saw[2] |= p.tier == 2 && p.blueprint == "broadside_cutter";
            }
        }
        assert_eq!(saw, [true, true, true]);
    }
}
