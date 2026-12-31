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
    /// 首行 `生命 氧气毫秒`，第二行饮食记录，后续可选 `hurt ...` / `effect ...` / `burn ...` 行。
    pub fn apply_remote_status(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        let mut lines = text.lines();
        let vitals = lines.next().unwrap_or("");
        let mut diet = "";
        let mut hurts = Vec::new();
        let mut effects = mw_vitals::StatusEffects::new();
        let mut notes = Vec::new();
        let mut remote_mode = None;
        let mut remote_hardcore = false;
        let mut burning_ms = 0;
        for line in lines {
            if let Some(parsed) = parse_remote_hurt(line) {
                hurts.push(parsed);
            } else if let Some(eff) = parse_remote_effect(line) {
                effects.insert_raw(eff);
            } else if let Some(parsed) = parse_remote_note(line) {
                notes.push(parsed);
            } else if let Some(mode) = parse_remote_mode(line) {
                remote_mode = Some(mode);
            } else if let Some(hc) = parse_remote_hardcore(line) {
                remote_hardcore = hc;
            } else if let Some(ms) = line.strip_prefix("burn ") {
                burning_ms = ms.trim().parse().unwrap_or(0);
            } else if line.starts_with("shield ") {
                continue;
            } else if diet.is_empty() && !line.trim().is_empty() && !line.starts_with("note ") {
                diet = line;
            }
        }
        if !vitals.trim().is_empty() {
            self.life.remote_mode = Some(remote_mode.unwrap_or(crate::survival::Mode::Survival));
            self.life.hardcore = remote_hardcore;
        }
        let now = self.dim.simulation.now_ms();
        let before = self.vitals_view().health;
        self.life.dom.restore_vitals(vitals, now);
        self.life.dom.restore_diet(diet);
        self.life
            .dom
            .replace_remote_status(effects, burning_ms, now);
        let after = self.vitals_view().health;
        if !self.fx.vitals_synced {
            self.fx.vitals_synced = true;
            if let Some(max_seq) = hurts.iter().map(|h| h.seq).max() {
                self.fx.remote_hurt_seq = self.fx.remote_hurt_seq.max(max_seq);
            }
            if let Some(max_note) = notes.iter().map(|n| n.seq).max() {
                self.fx.remote_note_seq = self.fx.remote_note_seq.max(max_note);
            }
            self.fx.last_health = Some(after);
            return;
        }
        for n in notes {
            if n.seq <= self.fx.remote_note_seq {
                continue;
            }
            self.fx.remote_note_seq = n.seq;
            let color = mw_circuit::note_pitch_color(mw_circuit::NotePitch::from_clamped(n.pitch));
            self.fx.push(crate::fx_events::FxEvent::NotePlay {
                at: [
                    n.cell[0] as f64 + 0.5,
                    n.cell[1] as f64 + 0.5,
                    n.cell[2] as f64 + 0.5,
                ],
                voice: n.voice.to_owned(),
                pitch: n.pitch,
                color,
            });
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

    /// 左键按下沿敲击音符盒：发送 `play` 意图，仅发声不改音高。
    pub(crate) fn pick_remote_note_strike(
        &mut self,
        input: &FrameInput,
        out: &mw_player::FrameOutput,
    ) {
        let pressed = input.attack_held && !self.fx.note_attack_was_held;
        self.fx.note_attack_was_held = input.attack_held;
        if !pressed {
            return;
        }
        let Some(hit) = out.target else {
            return;
        };
        let pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let is_note = self
            .block(pos)
            .and_then(|id| self.registry.def(id))
            .is_some_and(|d| mw_sandbox::signal_names::is_note_block(&d.name));
        if is_note {
            self.push_remote_use(RemoteCmd::Intent {
                system: "note_block".into(),
                verb: "play".into(),
                arg: format!("{},{},{}", pos.x, pos.y, pos.z),
            });
        }
    }
}

/// 解析 `mode <survival|creative|adventure|spectator>`。
fn parse_remote_mode(line: &str) -> Option<crate::survival::Mode> {
    let word = line.strip_prefix("mode ")?;
    crate::survival::Mode::from_key(word.trim())
}

/// 解析 `hardcore <0|1>`。
fn parse_remote_hardcore(line: &str) -> Option<bool> {
    match line.strip_prefix("hardcore ")?.trim() {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}

struct RemoteNote<'a> {
    seq: u64,
    voice: &'a str,
    pitch: u8,
    cell: [Coord; 3],
}

/// 解析 `note <seq> <voice> <semitone> <x> <y> <z>`。
fn parse_remote_note(line: &str) -> Option<RemoteNote<'_>> {
    let mut it = line.split_whitespace();
    if it.next()? != "note" {
        return None;
    }
    let seq = it.next()?.parse::<u64>().ok()?;
    let voice = it.next()?;
    mw_circuit::NoteVoice::from_key(voice)?;
    let pitch = it.next()?.parse::<u8>().ok()?;
    if pitch > mw_circuit::NotePitch::MAX {
        return None;
    }
    let x = it.next()?.parse::<Coord>().ok()?;
    let y = it.next()?.parse::<Coord>().ok()?;
    let z = it.next()?.parse::<Coord>().ok()?;
    if it.next().is_some() {
        return None;
    }
    Some(RemoteNote {
        seq,
        voice,
        pitch,
        cell: [x, y, z],
    })
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::remote;
    use crate::fx_events::FxEvent;

    #[test]
    fn remote_burning_follows_the_server_line() {
        let mut game = remote();
        game.apply_remote_status("20 15000\nstandard 20\nburn 4000");
        assert!(game.vitals_view().burning);
        game.apply_remote_status("19 15000\nstandard 20");
        assert!(!game.vitals_view().burning, "没有这一行就是灭了");
    }

    #[test]
    fn remote_note_lines_skip_initial_replay_dedup_and_reject_invalid() {
        let mut game = remote();
        game.apply_remote_status(
            "20 15000\nstandard 20\nnote 3 bell 12 4 5 6\nnote 4 unknown 12 4 5 6\nnote 5 bell 25 4 5 6",
        );
        assert!(
            game.fx.queued_for_test().is_empty(),
            "首次同步不应重放旧音符"
        );
        assert_eq!(game.fx.remote_note_seq, 3);

        game.apply_remote_status(
            "20 15000\nstandard 20\nnote 3 bell 12 4 5 6\nnote 6 copper_horn_3 24 8 64 -2\nnote 7 mob_warden 0 1 2 3",
        );
        let queued = game.fx.queued_for_test();
        assert_eq!(queued.len(), 2);
        assert!(matches!(
            &queued[0],
            FxEvent::NotePlay { at, voice, pitch, .. }
                if *at == [8.5, 64.5, -1.5] && voice == "copper_horn_3" && *pitch == 24
        ));
        assert!(matches!(
            &queued[1],
            FxEvent::NotePlay { at, voice, pitch, .. }
                if *at == [1.5, 2.5, 3.5] && voice == "mob_warden" && *pitch == 0
        ));
    }
}
