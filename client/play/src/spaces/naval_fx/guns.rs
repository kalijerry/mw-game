//! 舰炮快照差分：把 `GunFrame` 中的开炮（炮口火光与烟）与落点（水柱、船体、地形）转成海战表现事件。

use super::{norm_or_up, NavalFxCue, NavalFxHost, NavalFxKind};
use crate::spaces::fleet::Yard;
use glam::Vec3;
use mw_gun_deck::{GunFrame, GunState};
use mw_gunnery::STEP_HZ;
use mw_space_store::SpaceKey;
use mw_world::Coord;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub(super) struct ShellSeen {
    heavy: bool,
    vel: [f64; 3],
    step: u64,
}

fn dist_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

impl NavalFxHost {
    pub(in crate::spaces) fn on_gun_frame(&mut self, frame: &GunFrame, yard: Option<&Yard>) {
        let earliest = frame.step.saturating_sub(u64::from(10 * STEP_HZ));
        self.seen_shells.retain(|_, s| s.step >= earliest);
        self.seen_strikes.retain(|&(step, _, _)| step >= earliest);
        let mut next_turrets = BTreeMap::new();
        for &g in &frame.turrets {
            next_turrets.insert((g.space, g.ring), g);
        }
        if !self.primed {
            self.prime_gun_frame(frame, next_turrets);
            return;
        }
        let mut new_shells = Vec::new();
        for shot in &frame.shells {
            let fresh = !self.seen_shells.contains_key(&shot.id);
            self.seen_shells.insert(
                shot.id,
                ShellSeen {
                    heavy: shot.heavy,
                    vel: shot.velocity,
                    step: frame.step,
                },
            );
            if fresh {
                new_shells.push(*shot);
            }
        }
        let mut claimed = BTreeSet::new();
        let fired = self.detect_turret_fires(&next_turrets, &new_shells, &mut claimed, yard);
        if frame.step > self.last_step && !fired {
            for shot in &new_shells {
                if !claimed.contains(&shot.id) {
                    let kind = if shot.heavy {
                        NavalFxKind::MuzzleHeavy
                    } else {
                        NavalFxKind::MuzzleLight
                    };
                    let dir = Vec3::new(
                        shot.velocity[0] as f32,
                        shot.velocity[1] as f32,
                        shot.velocity[2] as f32,
                    );
                    self.emit(
                        NavalFxCue {
                            kind,
                            at: shot.at,
                            dir: norm_or_up(dir.to_array()),
                            intensity: 0.9,
                            space: 0,
                            heavy: shot.heavy,
                        },
                        true,
                    );
                }
            }
        }
        self.ingest_strikes(frame, earliest);
        self.prev_turrets = next_turrets;
        self.last_step = frame.step;
        self.unloading = None;
    }

    fn prime_gun_frame(
        &mut self,
        frame: &GunFrame,
        turrets: BTreeMap<(u32, [Coord; 3]), GunState>,
    ) {
        for shot in &frame.shells {
            self.seen_shells.insert(
                shot.id,
                ShellSeen {
                    heavy: shot.heavy,
                    vel: shot.velocity,
                    step: frame.step,
                },
            );
        }
        for &strike in &frame.events {
            self.seen_strikes
                .insert((strike.step, strike.id, strike.kind));
        }
        self.prev_turrets = turrets;
        self.last_step = frame.step;
        self.primed = true;
    }

    fn detect_turret_fires(
        &mut self,
        next: &BTreeMap<(u32, [Coord; 3]), GunState>,
        new_shells: &[mw_gun_deck::Shot],
        claimed: &mut BTreeSet<u64>,
        yard: Option<&Yard>,
    ) -> bool {
        let mut to_emit = Vec::new();
        for (&key, &prev) in &self.prev_turrets {
            let ready = prev.breech != 0 && prev.left == 0;
            let emptied = next.get(&key).is_some_and(|c| c.breech == 0);
            if !ready || !emptied || self.unloading == Some(key) {
                continue;
            }
            let launched = yard
                .and_then(|y| y.fleet.shown(SpaceKey(prev.space)))
                .and_then(|pose| prev.launch(pose));
            let (at, dir) = match launched {
                Some(f) => (
                    f.at.from_origin([0.0; 3]),
                    [
                        f.velocity[0] as f32,
                        f.velocity[1] as f32,
                        f.velocity[2] as f32,
                    ],
                ),
                None => {
                    let Some(s) = new_shells.first() else {
                        continue;
                    };
                    (
                        s.at,
                        [
                            s.velocity[0] as f32,
                            s.velocity[1] as f32,
                            s.velocity[2] as f32,
                        ],
                    )
                }
            };
            if let Some(s) = new_shells
                .iter()
                .min_by(|a, b| dist_sq(a.at, at).total_cmp(&dist_sq(b.at, at)))
            {
                claimed.insert(s.id);
            }
            let kind = if prev.heavy {
                NavalFxKind::MuzzleHeavy
            } else {
                NavalFxKind::MuzzleLight
            };
            to_emit.push(NavalFxCue {
                kind,
                at,
                dir: norm_or_up(dir),
                intensity: 1.0,
                space: prev.space,
                heavy: prev.heavy,
            });
        }
        let fired = !to_emit.is_empty();
        for cue in to_emit {
            self.emit(cue, true);
        }
        fired
    }

    fn ingest_strikes(&mut self, frame: &GunFrame, earliest: u64) {
        for &strike in &frame.events {
            let key = (strike.step, strike.id, strike.kind);
            if strike.step < earliest || !self.seen_strikes.insert(key) {
                continue;
            }
            let seen = self.seen_shells.get(&strike.id).copied();
            let heavy = seen.is_some_and(|s| s.heavy);
            let dir = match (strike.kind, seen) {
                (2, Some(s)) => norm_or_up([
                    -s.vel[0] as f32,
                    (-s.vel[1] as f32).max(0.25),
                    -s.vel[2] as f32,
                ]),
                _ => [0.0, 1.0, 0.0],
            };
            let (kind, intensity) = match strike.kind {
                0 => (NavalFxKind::WaterColumn, if heavy { 1.0 } else { 0.72 }),
                1 => (NavalFxKind::GroundHit, if heavy { 0.95 } else { 0.68 }),
                _ => (NavalFxKind::HullHit, if heavy { 1.0 } else { 0.78 }),
            };
            self.emit(
                NavalFxCue {
                    kind,
                    at: strike.at,
                    dir,
                    intensity,
                    space: strike.space,
                    heavy,
                },
                true,
            );
        }
    }
}
