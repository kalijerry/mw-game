//! 每个维度独立处理海上遭遇。玩家驾驶装有完整舰炮的船向前开，才会引来敌舰。
//! 敌舰就是普通车队空间。这里仅保留双方编号、舰长决策和战果，不再复制船体。
mod spawn;
mod store;

use super::state::AuthorityState;
use super::terrain::bulk::ChunkEdits;
use anyhow::Result;
use mw_enemy_ship::{Captain, Profile, Skill, Style};
use mw_session::PlayerId;
use mw_space_store::SpaceKey;
use mw_world::Coord;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Voyage {
    records: BTreeMap<PlayerId, Record>,
    next_search: u64,
}

#[derive(Default)]
struct Record {
    victories: u32,
    losses: u32,
    resume: u64,
    battle: Option<Battle>,
}

struct Battle {
    ship: SpaceKey,
    foe: SpaceKey,
    captain: Captain,
    ammo: u32,
    last_contact: u64,
    shots: BTreeMap<[Coord; 3], u32>,
}

fn profile(wins: u32) -> Profile {
    let (skill, style) = match wins {
        0 => (Skill::Recruit, Style::Charger),
        1 => (Skill::Regular, Style::Line),
        _ => (Skill::Veteran, Style::Skirmisher),
    };
    Profile { skill, style }
}

impl Voyage {
    pub(super) fn enemy(&self, key: SpaceKey) -> bool {
        self.records
            .values()
            .any(|r| r.battle.as_ref().is_some_and(|b| b.foe == key))
    }

    fn busy(&self, key: SpaceKey) -> bool {
        self.records.values().any(|r| {
            r.battle
                .as_ref()
                .is_some_and(|b| b.ship == key || b.foe == key)
        })
    }
}

impl AuthorityState {
    pub(super) fn step_voyage(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        let due: Vec<_> = self
            .decks
            .voyage
            .records
            .iter()
            .filter_map(|(&player, r)| {
                (r.battle.as_ref()?.captain.due_ms() <= now).then_some(player)
            })
            .collect();
        for player in due {
            self.fight(player, now)?;
        }
        if now < self.decks.voyage.next_search {
            return Ok(());
        }
        let Some(yard) = &self.decks.yard else {
            return Ok(());
        };
        if yard.drivers.is_empty() {
            return Ok(());
        }
        let sailing: Vec<_> = yard
            .drivers
            .iter()
            .filter_map(|(&key, driver)| {
                let fleet = &yard.fleet;
                if fleet.controls(key)?.throttle <= 0.0
                    || fleet.status(key)?.flood >= 0.85
                    || !self.decks.guns.armed(key)
                    || self.decks.voyage.busy(key)
                {
                    return None;
                }
                let mut center = self.decks.seat(key)?;
                center[1] -= 0.5;
                let [x, z] = fleet.heading(key)?.way().map(f64::from);
                let [dx, _, dz] = fleet.pose(key)?.way_out([x, 0., z]);
                let len = dx.hypot(dz);
                (len > 0.5).then_some((driver.player, key, center, [dx / len, dz / len]))
            })
            .collect();
        if !sailing.is_empty() {
            self.decks.voyage.next_search = now.saturating_add(1000);
        }
        for (player, ship, center, facing) in sailing {
            let record = self.decks.voyage.records.get(&player);
            if record.is_some_and(|r| r.battle.is_some() || r.resume > now)
                || !spawn::waterborne(self, center)
            {
                continue;
            }
            let wins = record.map_or(0, |r| r.victories);
            let profile = profile(wins);
            let Some(foe) = spawn::deploy(self, center, facing, profile, player)? else {
                continue;
            };
            // 舰长的偏差取决于世界和双方身份，首次收到驾驶输入的网络延迟不改变难度。
            let seed = self.server.world_seed ^ player.0.rotate_left(23) ^ u64::from(foe.0);
            self.decks.voyage.records.entry(player).or_default().battle = Some(Battle {
                ship,
                foe,
                captain: Captain::new(seed, profile),
                ammo: 48,
                last_contact: now,
                shots: BTreeMap::new(),
            });
            self.log_voyage()?;
            let kind = match profile.skill {
                Skill::Recruit => "巡逻艇",
                Skill::Regular => "护卫舰",
                Skill::Veteran => "游击舰",
            };
            self.decks
                .tell(player, format!("发现敌舰 · {kind}，准备迎战！"));
        }
        Ok(())
    }

    fn fight(&mut self, player: PlayerId, now: u64) -> Result<()> {
        let Some(mut battle) = self
            .decks
            .voyage
            .records
            .get_mut(&player)
            .and_then(|r| r.battle.take())
        else {
            return Ok(());
        };
        let sunk = |key| {
            if !self.decks.has_space(key) {
                return true;
            }
            self.decks.yard.as_ref().is_some_and(|y| {
                y.fleet.core(key).is_none() || y.fleet.status(key).is_some_and(|s| s.flood >= 0.85)
            })
        };
        let (won, lost) = (sunk(battle.foe), sunk(battle.ship));
        if won || lost {
            if let Some(yard) = &mut self.decks.yard {
                yard.fleet
                    .control(battle.foe, mw_fleet::Controls::default());
            }
            let record = self.decks.voyage.records.entry(player).or_default();
            record.victories = record.victories.saturating_add(u32::from(won));
            record.losses = record.losses.saturating_add(u32::from(lost));
            record.resume = now.saturating_add(120_000);
            self.log_voyage()?;
            let result = match (won, lost) {
                (true, true) => "双方舰船沉没",
                (true, false) => "敌舰已击沉",
                _ => "本舰沉没，战斗结束",
            };
            self.decks.tell(player, result.into());
            return Ok(());
        }
        let target = self.player_feet(player).and_then(|feet| {
            let fleet = &self.decks.yard.as_ref()?.fleet;
            // 任一船越过已加载边界都会冻结。等玩家靠近恢复，超时正常脱离。
            fleet.status(battle.foe)?;
            fleet.status(battle.ship)?;
            let at = self.decks.seat(battle.ship)?;
            let enemy = self.decks.seat(battle.foe)?;
            let near =
                |p: [f64; 3], q: [f64; 3]| (p[0] - q[0]).hypot(p[2] - q[2]) <= super::VEHICLE_RANGE;
            (near(at, feet) && near(enemy, at) && near(feet, enemy)).then_some(battle.ship)
        });
        if expired(&mut battle.last_contact, now, target.is_some()) {
            self.disengage(player, battle.foe, now);
            return self.log_voyage();
        }
        let ammo = battle.ammo;
        let result = self.step_enemy_captain(
            battle.foe,
            &mut battle.captain,
            target,
            player,
            &mut battle.ammo,
            &mut battle.shots,
        );
        let fired = battle.ammo != ammo;
        self.decks.voyage.records.entry(player).or_default().battle = Some(battle);
        result?;
        // 在下一拍可能产生破损前记下已经出膛的弹，崩溃重放也不能再发一次。
        if fired {
            self.log_voyage()?;
        }
        Ok(())
    }

    fn disengage(&mut self, player: PlayerId, foe: SpaceKey, now: u64) {
        if let Some(yard) = &mut self.decks.yard {
            yard.fleet.control(foe, mw_fleet::Controls::default());
        }
        let record = self.decks.voyage.records.entry(player).or_default();
        record.battle = None;
        record.resume = now.saturating_add(120_000);
        self.decks.tell(player, "已脱离海战".into());
    }

    /// 靠岸会移除附着空间。和停车写同一条日志，避免下一拍误报战沉。
    pub(super) fn end_parked_battle(&mut self, key: SpaceKey) {
        let found = self.decks.voyage.records.iter().find_map(|(&who, record)| {
            let battle = record.battle.as_ref()?;
            (battle.ship == key).then_some((who, battle.foe))
        });
        if let Some((who, foe)) = found {
            self.disengage(who, foe, self.world.now_ms());
            self.decks.record_voyage();
        }
    }

    fn log_voyage(&mut self) -> Result<()> {
        self.decks.record_voyage();
        self.commit_decks(None, &ChunkEdits::new(), Vec::new())
    }
}

fn expired(last_contact: &mut u64, now: u64, visible: bool) -> bool {
    if visible {
        *last_contact = now;
    }
    now.saturating_sub(*last_contact) >= 60_000
}

#[cfg(test)]
mod tests {
    use super::expired;

    #[test]
    fn a_frozen_ship_can_return_or_leave_after_a_minute() {
        let mut last = 5_000;
        assert!(!expired(&mut last, 64_999, false));
        assert!(!expired(&mut last, 65_000, true));
        assert!(!expired(&mut last, 124_999, false));
        assert!(expired(&mut last, 125_000, false));
    }
}
