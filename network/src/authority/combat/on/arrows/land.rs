//! 箭和弹丸能打什么、打中后怎么结算。

use crate::authority::mainline::combat_boss::{shoot_warden, SANCTUM_WARDEN_SPEC};
use crate::authority::quest::watch as quest;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_mod_combat::host::{
    shot_target, Flight, ShotEnd, ShotTarget, Strike, HOUND_KIND, HOUND_SPEC, MOB_KINDS, MOB_SPEC,
};
use mw_runtime::{ActorSpec, Residency};
use mw_session::PlayerId;

/// 牲畜作为靶子的盒子。
const ANIMAL_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 450,
    height_mm: 1_200,
    speed_mm_s: 0,
    residency: Residency::Persistent,
};

impl AuthorityState {
    pub(super) fn shot_targets(&self) -> Vec<ShotTarget> {
        let wildlife = &self.wildlife;
        let mobs = wildlife.active_of_any(&MOB_KINDS);
        let hounds = wildlife.active_of(HOUND_KIND);
        let animals = wildlife
            .active_actors()
            .into_iter()
            .filter(|(_, species, _)| species.starts_with("base:animal_"))
            .filter_map(|(id, _, _)| Some((id, wildlife.actor_record(id)?.pose)));
        let warden = wildlife.active_of(mw_mainline::ENTITY_SANCTUM_WARDEN);
        let boss = SANCTUM_WARDEN_SPEC;
        mobs.into_iter()
            .map(|(id, pose)| shot_target(id, &pose, &MOB_SPEC))
            .chain(
                hounds
                    .into_iter()
                    .map(|(id, pose)| shot_target(id, &pose, &HOUND_SPEC)),
            )
            .chain(
                warden
                    .into_iter()
                    .map(move |(id, pose)| shot_target(id, &pose, &boss)),
            )
            .chain(animals.map(|(id, pose)| shot_target(id, &pose, &ANIMAL_SPEC)))
            .collect()
    }

    pub(super) fn land_arrow(&mut self, flight: &Flight, end: ShotEnd) -> Result<()> {
        let id = match end {
            ShotEnd::Target { id, .. } => id,
            ShotEnd::Block { cell, .. } => {
                // 射中靶块：接通信号；若是玩家射出则把累计次数告诉射手。
                if let Some(hits) = self.circuit.site_mut().strike(cell) {
                    if flight.arrow.owner != 0 {
                        let text = format!("靶块中箭，累计 {hits} 次");
                        self.online.chat.tell(PlayerId(flight.arrow.owner), text)?;
                    }
                }
                return Ok(());
            }
            ShotEnd::Expired => return Ok(()),
        };
        let now = self.world.now_ms();
        let Some(rec) = self.wildlife.actor_record(id) else {
            return Ok(());
        };
        if self
            .wildlife
            .is_kind(id, mw_mainline::ENTITY_SANCTUM_WARDEN)
        {
            let (owner, damage) = (PlayerId(flight.arrow.owner), flight.arrow.damage);
            return shoot_warden(self, owner, id, damage);
        }
        if self.wildlife.is_kind(id, HOUND_KIND) {
            if self
                .combat
                .as_mut()
                .is_some_and(|c| c.host.hurt_hound(now, id))
            {
                self.wildlife.mark_hurt(id);
                self.wildlife.mark_down(id);
            }
            return Ok(());
        }
        if !MOB_KINDS.iter().any(|k| self.wildlife.is_kind(id, k)) {
            let kind = self.wildlife.kind_name(id);
            self.arrow_hunt(id, rec.pose.pos_mm)?;
            if flight.arrow.owner != 0 {
                quest::shot(self, PlayerId(flight.arrow.owner), id, kind);
            }
            return Ok(());
        }
        let Some(combat) = self.combat.as_mut() else {
            return Ok(());
        };
        if flight.arrow.owner != 0 {
            combat.host.player_struck(now, flight.arrow.owner);
        }
        match combat.host.arrow_strike(now, id, &rec.pose, &flight.arrow) {
            (Strike::Killed { loot, affixes, .. }, _) => {
                let spoils = super::super::suffocate::spoils_of(&self.wildlife, id, loot);
                let (owner, kind) = (PlayerId(flight.arrow.owner), self.wildlife.kind_name(id));
                self.wildlife.kill(id);
                if flight.arrow.owner != 0 {
                    quest::shot(self, owner, id, kind);
                    if affixes > 0 {
                        quest::signal(self, owner, "combat:elite_killed", 1);
                    }
                }
                self.land_mob_spoils(vec![(rec.pose.pos_mm, spoils)])?;
            }
            (Strike::Hit, pushed) => {
                self.wildlife.mark_hurt(id);
                if let Some(pose) = pushed {
                    self.wildlife.set_pose(id, pose);
                }
            }
            _ => {}
        }
        Ok(())
    }
}
