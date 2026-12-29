//! 采纳已核对通过的一步移动，并按权威位移累计饮食活动消耗。
use super::path::Accepted;
use super::AuthorityState;
use mw_session::PlayerId;
use mw_wire::MotionMode;

/// 判定疾跑的水平速度阈值（格/秒）：介于步行（4.3）与疾跑（5.6）之间。
const SPRINT_SPEED: f32 = 4.9;
/// 停止上报新步子后仍视为疾跑的宽限时间（游戏毫秒）。
const SPRINT_GRACE_MS: u64 = 250;

impl AuthorityState {
    /// 在线且位置已通过校验、非旁观模式的玩家与脚底位置（供机关与生物索敌排除旁观者）。
    pub(in crate::authority) fn online_targetable_feet(&self) -> Vec<(PlayerId, [f64; 3])> {
        self.online_feet()
            .into_iter()
            .filter(|(id, _)| !self.spectator(*id))
            .collect()
    }

    /// 身份取服务端的记录。
    pub(in crate::authority) fn creative(&self, id: PlayerId) -> bool {
        self.players
            .state
            .core(id.0)
            .is_some_and(|c| c.mode == mw_mod_player::Mode::Creative)
    }

    /// 玩家是否处于旁观模式。
    pub(in crate::authority) fn spectator(&self, id: PlayerId) -> bool {
        self.players
            .state
            .core(id.0)
            .is_some_and(|c| c.mode == mw_mod_player::Mode::Spectator)
    }

    /// 玩家是否具备模式自带飞行能力（创造或旁观）。
    pub(in crate::authority) fn mode_flight(&self, id: PlayerId) -> bool {
        self.players
            .state
            .core(id.0)
            .is_some_and(|c| c.mode.has_flight())
    }

    /// 这名玩家被指令放宽了多少。
    pub(in crate::authority) fn allowance(&self, id: PlayerId) -> mw_cheats::Motion {
        self.presence.3.get(&id).copied().unwrap_or_default()
    }

    /// 采纳在 `ms` 走到的一步，并累计权威移动活动消耗。
    pub(super) fn adopt(&mut self, id: PlayerId, step: Accepted, ms: u64) {
        let mut pose = step.pose;
        // 方向只用于核对本次移动，不留在位姿里转发给别人。
        pose.lift = None;
        let creative = self.mode_flight(id);
        let in_water = self.surroundings(id).in_water;
        let riding_mob = self.wildlife.rides(id.0);
        let holding_glider = self.players.state.core(id.0).is_some_and(|c| {
            c.active()
                .held()
                .map(|s| self.players.registry().get(s.item))
                .is_some_and(|d| d.key == "glider")
        });
        let mut act = mw_mod_diet::Activity::default();
        let mut adv_move: Option<(mw_packs::quests::MoveKind, u64, bool)> = None;
        let prev_chunk = self.presence.0.get(&id).map(|p| super::chunk(p.pose.feet));
        let prev_state = self.presence.0.get(&id).map(|p| (p.published, p.pose));
        if let Some(p) = self.presence.0.get_mut(&id) {
            let dt_ms = ms.saturating_sub(p.last_time_ms);
            if dt_ms > 0 {
                let d = [
                    pose.feet[0] - p.pose.feet[0],
                    pose.feet[1] - p.pose.feet[1],
                    pose.feet[2] - p.pose.feet[2],
                ]
                .map(|v| v as f32);
                let horiz = d[0].hypot(d[2]);
                if horiz.is_finite() && horiz <= 4.0 {
                    let speed = horiz / (dt_ms as f32 * 0.001);
                    let mm = (horiz * 1000.0).round() as u32;
                    let sprinting = speed > SPRINT_SPEED;
                    let riding = riding_mob || p.pose.aboard.is_some() || pose.aboard.is_some();
                    let jumped = d[1] > 0.12 && p.rel_vel[1] <= 0.1;
                    let move_kind = if riding {
                        mw_packs::quests::MoveKind::Ride
                    } else if in_water {
                        mw_packs::quests::MoveKind::Swim
                    } else if holding_glider && d[1] < -0.01 {
                        mw_packs::quests::MoveKind::Glide
                    } else if sprinting {
                        mw_packs::quests::MoveKind::Sprint
                    } else {
                        mw_packs::quests::MoveKind::Walk
                    };
                    if mm > 0 || jumped {
                        adv_move = Some((move_kind, u64::from(mm), jumped));
                    }
                    if !creative && !riding {
                        if in_water {
                            act.swim_mm = mm;
                        } else if sprinting {
                            act.sprint_mm = mm;
                        }
                        if jumped {
                            if sprinting {
                                act.sprint_jumps = 1;
                            } else {
                                act.jumps = 1;
                            }
                        }
                    }
                }
            }
            (p.pose, p.budget, p.published) = (pose, step.budget, true);
            (p.rel_vel, p.mode, p.last_time_ms) = (step.rel_vel, step.mode, ms);
            p.version = p.version.saturating_add(1);
        }
        if let Some((kind, mm, jumped)) = adv_move {
            crate::authority::quest::advancements::record_movement(self, id, kind, mm, jumped);
        }
        self.life.diets.record_activity(id.0, act);
        self.grants.track_position(id, pose.feet);
        if prev_chunk != Some(super::chunk(pose.feet)) {
            self.reconcile_residency();
        }
        // 每一步都带上：网络一卡就攒下好几步，只看最后一步会当成人一下跳远了，把载具丢下。
        self.drag_vehicle(id, pose.feet);
        if prev_state != Some((true, pose)) {
            self.notify_players_changed();
        }
    }

    /// 玩家此刻是否正在疾跑（供近战击退加成等服务端判定复用）。
    ///
    /// 基于服务端已采纳的权威主动速度、姿态与状态限制推导，不采信客户端自报。
    pub(in crate::authority) fn player_sprinting(&self, id: PlayerId) -> bool {
        let Some(entry) = self.presence.0.get(&id) else {
            return false;
        };
        if !entry.published
            || !self.live(id, entry)
            || entry.pose.crouching
            || entry.pose.prone
            || entry.mode != MotionMode::Active
            || self.mode_flight(id)
            || self.life.diets.sprint_blocked(id.0)
            || self.wildlife.rides(id.0)
            || self.surroundings(id).in_water
        {
            return false;
        }
        let now = self.world.now_ms();
        if now.saturating_sub(entry.last_time_ms) > SPRINT_GRACE_MS {
            return false;
        }
        entry.rel_vel[0].hypot(entry.rel_vel[2]) > SPRINT_SPEED
    }

    /// 一次上报核对完，按最后的位置更新其余状态。
    pub(super) fn settle_in(&mut self, id: PlayerId, now: u64) {
        let feet = self.presence.0[&id].pose.feet;
        self.online.active_players.insert(id, now);
        self.drag_vehicle(id, feet);
    }
}
