//! 位姿更新主流程：入场恢复（复用持久化记录）、元数据核验、统一物理核对与回执构造。
use super::motion::{clear, Budget};
use super::{hash_ticket, persist, physics, Entry};
use super::{AuthorityState, PlayerMove, PlayerPose, Presence};
use anyhow::{anyhow, ensure, Context, Result};
use mw_wire::{MotionMode, MoveMeta};

impl AuthorityState {
    #[cfg(test)]
    pub(in crate::authority) fn update_presence(
        &mut self,
        ticket: &[u8; 32],
        scope: &crate::dimension::DimScope,
        input: PlayerMove,
    ) -> Result<Presence> {
        self.update_presence_ext(ticket, scope, input, None)
            .map(|(p, _)| p)
    }

    /// 核对一次带可选版本化 [`MoveMeta`] 的入场、移动或离开请求。
    pub(super) fn update_presence_ext(
        &mut self,
        ticket: &[u8; 32],
        scope: &crate::dimension::DimScope,
        input: PlayerMove,
        meta: Option<&MoveMeta>,
    ) -> Result<(Presence, Option<MoveMeta>)> {
        self.expire_players();
        let (id, generation) = self
            .grants
            .authorize_any(ticket)
            .context("presence access denied")?;
        // 入队之后才发生的换维也使这条位姿作废：在写任何状态之前再判一次。
        self.route
            .dims
            .admit(id, scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
        let digest = hash_ticket(ticket);
        let now = self.server.started.elapsed().as_millis() as u64;
        let ms = self.world.now_ms();
        if input.lease == 0 {
            return self.admit_presence(ticket, (id, generation, digest), input, meta, (now, ms));
        }
        let p = self.presence.0.get(&id).context("expired presence")?;
        let (lease, sequence) = (input.lease, input.sequence);
        ensure!(
            p.lease == lease && p.generation == generation && p.digest == digest,
            "stale lease"
        );
        ensure!(
            input.pose.is_none() || sequence > p.last_input.sequence || input == p.last_input,
            "stale movement"
        );
        let turn = p.walk.turn();
        let Some(proposed) = input.pose else {
            let pose = self.pose_now(id, p);
            if input.sequence == PlayerMove::KEEPALIVE {
                self.renew_lease(id);
                return Ok((
                    super::dig::quiet_presence(lease, sequence, turn, pose),
                    None,
                ));
            }
            let out_meta = meta.map(|_| {
                let sp = pose.aboard.map(|a| a.space);
                physics::server_meta(
                    self.route.cur_dim.as_str(),
                    sp,
                    ms,
                    p.version,
                    p.mode,
                    p.rel_vel,
                )
            });
            self.note_logout(id);
            self.leave(id);
            return Ok((
                super::dig::quiet_presence(lease, sequence, turn, pose),
                out_meta,
            ));
        };
        if input == p.last_input {
            // 站着不动时客户端反复报同一步：人还在，租约要续，也照常算作在原处活动。
            let p = self.presence.0.get_mut(&id).unwrap();
            p.last_ms = now;
            if p.published {
                self.settle_in(id, now);
            }
        } else {
            self.apply_presence_move(ticket, id, input, proposed, meta, (now, ms))?;
        }
        let players = self.visible(id, ticket);
        let cur = &self.presence.0[&id];
        let pose = self.pose_now(id, cur);
        let out_meta = meta.map(|_| {
            let sp = pose.aboard.map(|a| a.space);
            physics::server_meta(
                self.route.cur_dim.as_str(),
                sp,
                ms,
                cur.version,
                cur.mode,
                cur.rel_vel,
            )
        });
        Ok((
            Presence {
                lease,
                sequence,
                turn,
                pose,
                held: self.held_news(id, &players),
                armor: self.armor_news(id, &players),
                dig: self.dig_news(id, ticket, &players),
                why: self.presence.0[&id].walk.why,
                players,
            },
            out_meta,
        ))
    }

    fn admit_presence(
        &mut self,
        ticket: &[u8; 32],
        (id, generation, digest): (mw_session::PlayerId, u64, [u8; 32]),
        input: PlayerMove,
        meta: Option<&MoveMeta>,
        (now, ms): (u64, u64),
    ) -> Result<(Presence, Option<MoveMeta>)> {
        ensure!(!self.presence.0.contains_key(&id), "player already joined");
        super::super::spawn::prepare_landing(self, ticket);
        let restored = self
            .decks
            .saved_players
            .get(&id)
            .and_then(|s| persist::resolve_restore(self, ticket, id, s, ms));
        let (pose, rel_vel, mode, version) = match restored {
            Some(ok) => ok,
            None => match self.restore_legacy_ring(id, ms) {
                Some(ok) => ok,
                None => {
                    let feet = mw_wire::wire_feet(super::super::spawn::landing_feet(self, ticket)?);
                    ensure!(clear(self, ticket, feet, feet), "spawn unavailable");
                    let pose = PlayerPose {
                        feet,
                        ..Default::default()
                    };
                    (pose, [0.0; 3], MotionMode::Passive, 0)
                }
            },
        };
        let mut bytes = [0; 8];
        aws_lc_rs::rand::fill(&mut bytes).map_err(|_| anyhow!("lease unavailable"))?;
        let lease = u64::from_le_bytes(bytes).max(1);
        self.presence.0.insert(
            id,
            Entry {
                digest,
                generation,
                lease,
                last_ms: now,
                last_input: input,
                pose,
                published: false,
                budget: Budget::new(ms),
                told: Default::default(),
                told_armor: Default::default(),
                told_dig: Default::default(),
                dig: None,
                walk: Default::default(),
                rel_vel,
                last_time_ms: ms,
                version,
                mode,
            },
        );
        self.presence.1.remove(&id);
        self.presence.3.remove(&id);
        let _ = self.motion.forces.register_target(id.0, 1.0, None);
        self.grants.track_position(id, pose.feet);
        // 读回船上的玩家时，原落脚处可能离船很远。第一步上报之前就要能
        // 查到身体周围的主世界碰撞，此时玩家还没接手驾驶，船体补载尚未开始。
        if pose
            .aboard
            .is_some_and(|a| self.decks.seat(mw_space_store::SpaceKey(a.space)).is_some())
        {
            for pos in super::body_chunks(pose.feet) {
                if self.grants.authorize(ticket, pos).is_some() {
                    let _ = self.ensure_resident(pos);
                }
            }
        }
        self.reconcile_residency();
        let out_meta = meta.map(|_| {
            let sp = pose.aboard.map(|a| a.space);
            physics::server_meta(self.route.cur_dim.as_str(), sp, ms, version, mode, rel_vel)
        });
        Ok((super::dig::quiet_presence(lease, 0, 0, pose), out_meta))
    }

    fn apply_presence_move(
        &mut self,
        ticket: &[u8; 32],
        id: mw_session::PlayerId,
        input: PlayerMove,
        proposed: PlayerPose,
        meta: Option<&MoveMeta>,
        (now, ms): (u64, u64),
    ) -> Result<()> {
        let p = &self.presence.0[&id];
        if let Some(m) = meta {
            let sp = proposed.aboard.map(|a| a.space);
            if let Err(e) = physics::verify_meta(
                self.route.cur_dim.as_str(),
                sp,
                ms,
                p.last_time_ms,
                p.version,
                m,
            ) {
                self.presence.2.record(super::stats::RejectReason::Other);
                return Err(anyhow!("{e}"));
            }
        }
        let creative = self.creative(id);
        let claimed = meta.map(|m| &m.motion);
        let accepted = self.judge(id, ticket, (p, p.mode), proposed, (ms, creative), claimed);
        let p = self.presence.0.get_mut(&id).unwrap();
        p.last_input = input;
        p.last_ms = now;
        match accepted {
            Ok(step) => {
                let from = self.presence.0[&id].pose.feet;
                self.adopt(id, step, ms);
                // 单点上报和逐步上报走的是同一段路，落差要接着算。
                self.note_fall(id, ticket, from, proposed.lift);
                self.settle_in(id, now);
            }
            Err(reason) => self.presence.2.record(reason),
        }
        Ok(())
    }

    fn restore_legacy_ring(
        &mut self,
        id: mw_session::PlayerId,
        ms: u64,
    ) -> Option<(PlayerPose, [f32; 3], MotionMode, u64)> {
        if !self.decks.saved_players.is_empty() {
            return None;
        }
        let chosen = self
            .decks
            .legacy
            .players
            .iter()
            .find_map(|(&key, legacy)| {
                let deck = self.decks.at(key.0, ms)?;
                let local = deck
                    .placed
                    .grid
                    .unwind(legacy.player.carried.pos.to_array());
                let aboard = crate::authority::Aboard {
                    space: key.0,
                    feet: local.map(|v| v as f32),
                    yaw: legacy.player.carried.look.yaw,
                    pitch: legacy.player.carried.look.pitch,
                };
                super::aboard::held_check(self, &deck, &aboard)
                    .then(|| (key, deck.placed.point_out(local), aboard))
            })?;
        let (key, feet, aboard) = chosen;
        let legacy = self.decks.legacy.players.remove(&key)?;
        if let Some(notice) = legacy.notice {
            self.decks.legacy.notices.retain(|n| n != &notice);
            self.decks.tell(id, notice);
        }
        let pose = PlayerPose {
            feet,
            yaw: legacy.player.carried.look.yaw,
            pitch: legacy.player.carried.look.pitch,
            aboard: Some(aboard),
            lift: None,
            crouching: legacy.player.crouching,
            prone: false,
            swinging: false,
            hand: Default::default(),
        };
        Some((
            pose,
            legacy.player.carried.vel.to_array(),
            MotionMode::Passive,
            0,
        ))
    }
}

#[cfg(test)]
mod tests;
