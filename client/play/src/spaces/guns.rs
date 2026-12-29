//! 炮位和舰炮画面只跟随所属维度的权威快照。开火前后都不预测背包或方块变化。

mod control;
mod damage;
mod draw;
mod impact;
mod salute;
mod sounds;

use super::fleet::Yard;
use crate::i18n::{tr, tr_args};
use crate::VoxelGame;
use glam::{DVec3, Vec3};
use mw_gun_deck::{GunBlocks, GunFrame, GunState};
use mw_gunnery::{Caliber, STEP_HZ};
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos, Coord};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Guns {
    frame: GunFrame,
    station: Option<Station>,
    /// 快照到达后经过了多久，仅供画面插值。
    elapsed: f32,
    effects: Vec<Effect>,
    /// 只记录本次快照配对成功的弹号，避免齐射时用错另一根炮管的位置。
    origins: std::collections::BTreeMap<u64, DVec3>,
    impacts: impact::Impacts,
    sounds: sounds::Voices,
    seen: BTreeSet<(u64, u64, u8)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Muzzle,
    Splash,
    Hit,
    Spark,
    Smoke,
    Seam,
    Leak,
}

#[derive(Clone, Copy, Debug)]
struct Effect {
    at: DVec3,
    dir: Vec3,
    kind: Kind,
    age: f32,
    strength: f32,
    anchor: Option<impact::Anchor>,
}

impl Effect {
    fn new(kind: Kind, at: DVec3, dir: Vec3, strength: f32) -> Self {
        Self {
            at,
            dir,
            kind,
            age: 0.,
            strength,
            anchor: None,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Station {
    space: u32,
    ring: [Coord; 3],
    he: bool,
    attack: bool,
    /// 连续转动时只发最新的一次瞄准，避免堵住装填和开火。
    wait: f32,
    sent: Option<(i32, i32)>,
}

impl Station {
    fn state(&self, frame: &GunFrame) -> Option<GunState> {
        frame
            .turrets
            .iter()
            .copied()
            .find(|g| g.space == self.space && g.ring == self.ring)
    }
}

fn caliber(heavy: bool) -> Caliber {
    if heavy {
        Caliber::Heavy
    } else {
        Caliber::Light
    }
}

fn status(gun: GunState) -> String {
    if gun.breech == 0 {
        tr("play.gun.empty")
    } else if gun.left == 0 {
        tr("play.gun.loaded")
    } else {
        let secs = format!("{:.1}", gun.left as f32 / STEP_HZ as f32);
        tr_args("play.gun.loading", &[("secs", &secs)])
    }
}

impl Guns {
    fn emit(&mut self, effect: Effect) {
        if self.effects.len() >= 96 {
            self.effects.remove(0);
        }
        self.sounds.enqueue(effect);
        self.effects.push(effect);
    }

    fn receive(&mut self, frame: GunFrame, notes: &mut Vec<String>, yard: Option<&Yard>) {
        if frame.step < self.frame.step {
            return;
        }
        if let Some(station) = self.station {
            if let Some(gun) = station.state(&frame) {
                let chamber = |g: GunState| (g.breech, g.left == 0);
                if station.state(&self.frame).map(chamber) != Some(chamber(gun)) {
                    notes.push(status(gun));
                }
            } else {
                self.station = None;
                notes.push(tr("play.gun.leave"));
            }
        }
        self.origins.clear();
        self.salute(&frame, yard);
        // 一发穿甲弹可能先落水再中船，两个事件都要让玩家看到。
        let earliest = frame.step.saturating_sub(u64::from(10 * STEP_HZ));
        self.seen.retain(|&(step, _, _)| step >= earliest);
        for &strike in &frame.events {
            let key = (strike.step, strike.id, strike.kind);
            if strike.step >= earliest && self.seen.insert(key) {
                self.strike(strike, &frame, yard);
                if self.station.is_some() {
                    notes.push(tr(match strike.kind {
                        0 => "play.gun.splash",
                        1 => "play.gun.ground",
                        _ => "play.gun.hit",
                    }));
                }
            }
        }
        if self.frame.step != frame.step || self.frame.shells != frame.shells {
            self.elapsed = 0.;
        }
        self.frame = frame;
    }

    fn tick(&mut self, dt: f32, yard: Option<&Yard>) {
        self.elapsed += dt;
        self.effects.retain_mut(|effect| {
            effect.age += dt;
            effect.age < 1.5 && effect.track(yard)
        });
        self.update_impacts(dt, yard);
        // 零时长帧只收包，留给下一次实际推进时混音。
        if dt > 0. {
            self.sounds.advance();
        }
    }
}

impl VoxelGame {
    /// 装入本维度最新的舰炮快照。延迟到达的旧帧不能复活炮弹或重复显示落点。
    pub fn apply_guns(&mut self, frame: GunFrame) {
        if self.remote_life.is_some() && frame.dim == self.dims.active().as_str() {
            let host = &mut self.dim.spaces;
            host.guns
                .receive(frame, &mut self.life.pending_notices, host.yard.as_ref());
        }
    }

    pub(crate) fn forget_guns(&mut self) {
        self.dim.spaces.guns = Guns::default();
    }

    pub(super) fn open_gun(&mut self, key: SpaceKey, at: BlockPos, block: BlockId) -> bool {
        let Some(caliber) = GunBlocks::read(&*self.registry).and_then(|b| b.ring(block)) else {
            return false;
        };
        let guns = &mut self.dim.spaces.guns;
        let mut station = Station {
            space: key.0,
            ring: [at.x, at.y, at.z],
            wait: 0.2,
            ..Station::default()
        };
        let note = if let Some(gun) = station.state(&guns.frame) {
            station.he = gun.breech == 2;
            guns.station = Some(station);
            tr("play.gun.enter")
        } else {
            let spec = caliber.spec();
            tr_args(
                "play.gun.missing",
                &[
                    ("min", &spec.min_barrel.to_string()),
                    ("max", &spec.max_barrel.to_string()),
                ],
            )
        };
        self.life.pending_notices.push(note);
        true
    }
}
