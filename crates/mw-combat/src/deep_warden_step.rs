//! 深暗盲守状态机的感知输入（尖啸/震动/嗅探）与按刻推进实现。

use mw_coord::Coord;

use crate::deep_warden::{
    compute_sonic_blast, spherical_distance_sq, DeepWardenEvent, DeepWardenPhase, DeepWardenState,
    VibrationEvent, DEEP_WARDEN_ANGER_DECAY_INTERVAL_TICKS, DEEP_WARDEN_BURROW_TICKS,
    DEEP_WARDEN_EMERGE_TICKS, DEEP_WARDEN_ENRAGED_THRESHOLD, DEEP_WARDEN_IDLE_BURROW_TICKS,
    DEEP_WARDEN_LISTEN_RADIUS, DEEP_WARDEN_SNIFF_ANGER, DEEP_WARDEN_SNIFF_RADIUS,
    DEEP_WARDEN_SONIC_COOLDOWN_TICKS, DEEP_WARDEN_SONIC_DAMAGE, DEEP_WARDEN_SONIC_KNOCKBACK_H_BPS,
    DEEP_WARDEN_SONIC_KNOCKBACK_V_BPS, DEEP_WARDEN_SONIC_RANGE,
};

impl DeepWardenState {
    /// 记录一次深暗尖啸器触发；警告等级升至 4 时使蛰伏的盲守破土而出。
    pub fn record_shriek(&mut self, event: VibrationEvent) -> Vec<DeepWardenEvent> {
        let mut out = Vec::new();
        if self.is_defeated() {
            return out;
        }
        let triggered = self.warning.record_shriek();
        if triggered && self.phase == DeepWardenPhase::Dormant {
            self.phase = DeepWardenPhase::Emerging {
                remaining_ticks: DEEP_WARDEN_EMERGE_TICKS,
            };
            self.add_anger(event.source_id, event.kind.anger_gain(), event.pos);
            out.push(DeepWardenEvent::StartedEmerging);
            return out;
        }
        if !event.occluded {
            out.extend(self.on_vibration(event));
        }
        out
    }

    /// 监听一次震动事件（被阻尼材料遮挡或超出监听半径时忽略）。
    pub fn on_vibration(&mut self, event: VibrationEvent) -> Vec<DeepWardenEvent> {
        let mut out = Vec::new();
        if event.occluded || !self.is_active() {
            return out;
        }
        if spherical_distance_sq(self.pos, event.pos, DEEP_WARDEN_LISTEN_RADIUS).is_none() {
            return out;
        }
        self.add_anger(event.source_id, event.kind.anger_gain(), event.pos);
        self.sync_target_phase(event.pos, &mut out);
        out
    }

    /// 嗅探半径内的目标并累积愤怒值。
    pub fn sniff_target(&mut self, target_id: u64, target_pos: [Coord; 3]) -> Vec<DeepWardenEvent> {
        let mut out = Vec::new();
        if !self.is_active() {
            return out;
        }
        if spherical_distance_sq(self.pos, target_pos, DEEP_WARDEN_SNIFF_RADIUS).is_none() {
            return out;
        }
        self.add_anger(target_id, DEEP_WARDEN_SNIFF_ANGER, target_pos);
        self.sync_target_phase(target_pos, &mut out);
        out
    }

    fn decay_anger(&mut self, delta_ticks: u64) {
        self.anger_decay_accum_ticks = self.anger_decay_accum_ticks.saturating_add(delta_ticks);
        let drops = self.anger_decay_accum_ticks / DEEP_WARDEN_ANGER_DECAY_INTERVAL_TICKS;
        if drops == 0 {
            return;
        }
        self.anger_decay_accum_ticks %= DEEP_WARDEN_ANGER_DECAY_INTERVAL_TICKS;
        let dec = drops.min(u64::from(u16::MAX)) as u16;
        self.anger_by_target.retain(|_, anger| {
            *anger = anger.saturating_sub(dec);
            *anger > 0
        });
    }

    /// 按游戏刻确定性推进状态机、警告衰减、愤怒衰减与音爆蓄力。
    pub fn advance_ticks(&mut self, delta_ticks: u64) -> Vec<DeepWardenEvent> {
        let mut out = Vec::new();
        if self.is_defeated() || delta_ticks == 0 {
            return out;
        }
        self.elapsed_ticks = self.elapsed_ticks.saturating_add(delta_ticks);
        self.warning.advance_ticks(delta_ticks);
        self.decay_anger(delta_ticks);
        let dec = delta_ticks.min(u64::from(u32::MAX)) as u32;
        self.sonic_cooldown_ticks = self.sonic_cooldown_ticks.saturating_sub(dec);

        match self.phase {
            DeepWardenPhase::Dormant | DeepWardenPhase::Defeated => {}
            DeepWardenPhase::Emerging { remaining_ticks } => {
                let next = remaining_ticks.saturating_sub(dec);
                if next == 0 {
                    out.push(DeepWardenEvent::FinishedEmerging);
                    if let Some((target_id, _)) = self.primary_enraged_target() {
                        self.phase = DeepWardenPhase::Chasing { target_id };
                        out.push(DeepWardenEvent::EnteredChasing { target_id });
                    } else {
                        self.phase = DeepWardenPhase::Investigating {
                            target_pos: self.pos,
                            idle_remaining_ticks: DEEP_WARDEN_IDLE_BURROW_TICKS,
                        };
                    }
                } else {
                    self.phase = DeepWardenPhase::Emerging {
                        remaining_ticks: next,
                    };
                }
            }
            DeepWardenPhase::Investigating {
                target_pos,
                idle_remaining_ticks,
            } => {
                if let Some((target_id, _)) = self.primary_enraged_target() {
                    self.phase = DeepWardenPhase::Chasing { target_id };
                    out.push(DeepWardenEvent::EnteredChasing { target_id });
                } else {
                    let next = idle_remaining_ticks.saturating_sub(dec);
                    if next == 0 {
                        self.phase = DeepWardenPhase::Burrowing {
                            remaining_ticks: DEEP_WARDEN_BURROW_TICKS,
                        };
                        out.push(DeepWardenEvent::StartedBurrowing);
                    } else {
                        self.phase = DeepWardenPhase::Investigating {
                            target_pos,
                            idle_remaining_ticks: next,
                        };
                    }
                }
            }
            DeepWardenPhase::Chasing { target_id } => {
                if self.anger_for(target_id) < DEEP_WARDEN_ENRAGED_THRESHOLD {
                    if let Some((new_id, _)) = self.primary_enraged_target() {
                        self.phase = DeepWardenPhase::Chasing { target_id: new_id };
                        out.push(DeepWardenEvent::EnteredChasing { target_id: new_id });
                    } else {
                        let last = self
                            .last_known_positions
                            .get(&target_id)
                            .copied()
                            .unwrap_or(self.pos);
                        self.phase = DeepWardenPhase::Investigating {
                            target_pos: last,
                            idle_remaining_ticks: DEEP_WARDEN_IDLE_BURROW_TICKS,
                        };
                    }
                }
            }
            DeepWardenPhase::SonicCharging {
                target_id,
                charge_remaining_ticks,
            } => {
                let next = charge_remaining_ticks.saturating_sub(dec);
                if next == 0 {
                    let target_pos = self
                        .last_known_positions
                        .get(&target_id)
                        .copied()
                        .unwrap_or(self.pos);
                    if let Some(hit) = compute_sonic_blast(
                        self.pos,
                        target_pos,
                        DEEP_WARDEN_SONIC_RANGE,
                        DEEP_WARDEN_SONIC_DAMAGE,
                        DEEP_WARDEN_SONIC_KNOCKBACK_H_BPS,
                        DEEP_WARDEN_SONIC_KNOCKBACK_V_BPS,
                    ) {
                        out.push(DeepWardenEvent::SonicBlastFired(hit));
                    }
                    self.sonic_cooldown_ticks = DEEP_WARDEN_SONIC_COOLDOWN_TICKS;
                    self.phase = DeepWardenPhase::Chasing { target_id };
                } else {
                    self.phase = DeepWardenPhase::SonicCharging {
                        target_id,
                        charge_remaining_ticks: next,
                    };
                }
            }
            DeepWardenPhase::Burrowing { remaining_ticks } => {
                let next = remaining_ticks.saturating_sub(dec);
                if next == 0 {
                    self.phase = DeepWardenPhase::Dormant;
                    self.anger_by_target.clear();
                    self.last_known_positions.clear();
                    out.push(DeepWardenEvent::ReturnedDormant);
                } else {
                    self.phase = DeepWardenPhase::Burrowing {
                        remaining_ticks: next,
                    };
                }
            }
        }
        out
    }
}
