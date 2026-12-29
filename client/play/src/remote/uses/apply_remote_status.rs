//! 从 `uses` 拆出：`apply_remote_status`、`remote_death`、`parse_remote_hurt`。

use super::*;

/// 解析 `hurt <seq> <source> <amount> <vx> <vy> <vz> <has_from> <fx> <fy> <fz>`。
pub(super) fn parse_remote_hurt(line: &str) -> Option<RemoteHurt<'_>> {
    let mut it = line.split_whitespace();
    if it.next()? != "hurt" {
        return None;
    }
    let seq = it.next()?.parse::<u64>().ok()?;
    let source = it.next()?;
    let amount = it.next()?.parse::<u32>().ok()?;
    let vx = it.next()?.parse::<i32>().ok()?;
    let vy = it.next()?.parse::<i32>().ok()?;
    let vz = it.next()?.parse::<i32>().ok()?;
    let has_from = it.next()?.parse::<u8>().ok()?;
    let fx = it.next()?.parse::<i64>().ok()?;
    let fy = it.next()?.parse::<i64>().ok()?;
    let fz = it.next()?.parse::<i64>().ok()?;
    let from = (has_from != 0).then_some([
        fx as f64 / 1_000.0,
        fy as f64 / 1_000.0,
        fz as f64 / 1_000.0,
    ]);
    Some(RemoteHurt {
        seq,
        source,
        amount,
        knockback_mm_s: [vx, vy, vz],
        from,
    })
}

/// 解析 `effect <code> <amplifier> <remaining_ms>`。
pub(super) fn parse_remote_effect(line: &str) -> Option<mw_vitals::ActiveEffect> {
    let mut it = line.split_whitespace();
    if it.next()? != "effect" {
        return None;
    }
    let code = it.next()?.parse::<u8>().ok()?;
    let kind = mw_vitals::StatusKind::from_code(code)?;
    let amplifier = it.next()?.parse::<u8>().ok()?;
    let remaining_ms = it.next()?.parse::<u64>().ok()?;
    if it.next().is_some() {
        return None;
    }
    (remaining_ms > 0).then(|| mw_vitals::ActiveEffect::new(kind, amplifier, remaining_ms, 0))
}

impl VoxelGame {
    /// 服务端下发的体征、饮食、状态效果与可选受击同步行：
    /// 首行 `生命 氧气毫秒`，第二行饮食记录，后续可选 `hurt ...` / `effect ...` 行。
    pub fn apply_remote_status(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        let mut lines = text.lines();
        let vitals = lines.next().unwrap_or("");
        let mut diet = "";
        let mut hurts = Vec::new();
        let mut effects = mw_vitals::StatusEffects::new();
        for line in lines {
            if let Some(parsed) = parse_remote_hurt(line) {
                hurts.push(parsed);
            } else if let Some(eff) = parse_remote_effect(line) {
                effects.insert_raw(eff);
            } else if line.starts_with("shield ") {
                continue;
            } else if diet.is_empty() && !line.trim().is_empty() {
                diet = line;
            }
        }
        let now = self.dim.simulation.now_ms();
        let before = self.vitals_view().health;
        self.life.dom.restore_vitals(vitals, now);
        self.life.dom.restore_diet(diet);
        self.life.dom.replace_remote_effects(effects, now);
        let after = self.vitals_view().health;
        if !self.fx.vitals_synced {
            self.fx.vitals_synced = true;
            if let Some(max_seq) = hurts.iter().map(|h| h.seq).max() {
                self.fx.remote_hurt_seq = self.fx.remote_hurt_seq.max(max_seq);
            }
            self.fx.last_health = Some(after);
            return;
        }
        let mut applied_new = false;
        for h in &hurts {
            if h.seq <= self.fx.remote_hurt_seq {
                continue;
            }
            self.fx.remote_hurt_seq = h.seq;
            applied_new = true;
            if !self.vitals_view().dead && h.knockback_mm_s != [0; 3] {
                let kb = glam::Vec3::from_array(h.knockback_mm_s.map(|v| v as f32 / 1_000.0));
                crate::physics_host::blast::settle::apply_player_knockback(
                    &mut self.player.body.vel,
                    kb,
                );
            }
            if h.source == "mob" {
                self.nearest_mob_strikes();
            }
            if h.amount > 0 {
                self.fx.remote_hurts.push((h.amount, h.from));
            }
        }
        if applied_new {
            self.fx.last_health = Some(after);
        } else if hurts.is_empty() && after < before {
            self.nearest_mob_strikes();
        }
    }

    /// 服务端通知本玩家死亡：给界面一份与单机相同的死亡记录。
    ///
    /// 位置取本机当前位置（以服务端上报为准）。
    pub fn remote_death(&mut self, relic: Option<[Coord; 3]>, cause: DamageSource) -> Death {
        self.mark_remote_dead();
        Death {
            at: self.player.body.pos,
            source: cause,
            relic: relic.map(|p| BlockPos::new(p[0], p[1], p[2])),
        }
    }
}
