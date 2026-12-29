//! 在炮位接管鼠标和选弹键，视线按当前船姿转回炮塔的相对角度。

use super::{caliber, status, Station};
use crate::i18n::{tr, tr_args};
use crate::look_info::LookInfo;
use crate::{RemoteCmd, VoxelGame};
use glam::DVec3;
use mw_gun_deck::{GunAction, GunOrder, GunState};
use mw_gunnery::{Angle, Pose, DEGREE};
use mw_player::FrameInput;
use mw_space_store::SpaceKey;

#[derive(Clone, Copy)]
struct Aim {
    yaw: Angle,
    pitch: Angle,
    limited: bool,
}

fn aim(gun: GunState, [x, y, z]: [f64; 3]) -> Aim {
    let angle = |rad: f64| (rad.to_degrees() * f64::from(DEGREE)).round() as Angle;
    let half = 180 * DEGREE;
    let yaw = (angle(z.atan2(x)) - gun.facing + half).rem_euclid(half * 2) - half;
    let pitch = angle(y.atan2(x.hypot(z)));
    let spec = caliber(gun.heavy).spec();
    let (low, high) = (spec.min_pitch, spec.max_pitch);
    Aim {
        yaw: yaw.clamp(-spec.half_arc, spec.half_arc),
        pitch: pitch.clamp(low, high),
        limited: yaw.abs() > spec.half_arc || !(low..=high).contains(&pitch),
    }
}

fn shell(heavy: bool, he: bool) -> String {
    let caliber = tr(if heavy {
        "play.gun.heavy"
    } else {
        "play.gun.light"
    });
    let ammo = tr(if he { "play.gun.he" } else { "play.gun.ap" });
    tr_args("play.gun.shell", &[("caliber", &caliber), ("ammo", &ammo)])
}

fn angles(key: &str, yaw: Angle, pitch: Angle) -> String {
    let degrees = |v: Angle| format!("{:.1}", f64::from(v) / f64::from(DEGREE));
    tr_args(key, &[("yaw", &degrees(yaw)), ("pitch", &degrees(pitch))])
}

impl Station {
    fn action(
        &mut self,
        gun: GunState,
        target: Aim,
        keys: &FrameInput,
        notes: &mut Vec<String>,
    ) -> Option<GunAction> {
        let trigger = keys.attack_held && !self.attack;
        self.attack = keys.attack_held;
        if gun.breech == 0 {
            let he = match keys.slot_key {
                Some(0) => false,
                Some(1) => true,
                _ => self.he ^ (keys.scroll % 2 != 0),
            };
            if self.he != he {
                notes.push(shell(gun.heavy, he));
                self.he = he;
            }
        }
        if keys.use_pressed {
            return Some(if gun.breech == 0 {
                GunAction::Load { he: self.he }
            } else {
                GunAction::Unload
            });
        }
        if trigger {
            if gun.breech == 0 || gun.left > 0 {
                notes.push(status(gun));
            } else {
                notes.push(tr("play.gun.firing"));
                return Some(GunAction::Fire);
            }
        }
        let Aim { yaw, pitch, .. } = target;
        if self.wait <= 0. && self.sent != Some((yaw, pitch)) {
            self.sent = Some((yaw, pitch));
            self.wait = 0.4;
            return Some(GunAction::Aim { yaw, pitch });
        }
        None
    }
}

impl VoxelGame {
    pub(super) fn at_gun(&self, station: Station) -> Option<(GunState, Pose)> {
        let host = &self.dim.spaces;
        let gun = station.state(&host.guns.frame)?;
        let pose = host.yard.as_ref()?.fleet.shown(SpaceKey(station.space))?;
        Some((gun, pose))
    }

    pub(crate) fn gun_input(&mut self, input: &mut FrameInput, dt: f32, notes: &mut Vec<String>) {
        let dt = dt.max(0.);
        let guns = &mut self.dim.spaces.guns;
        guns.tick(dt);
        let Some(mut station) = guns.station.take() else {
            return;
        };
        // 不让炮位的左、右键同时挖、放、攻击，视角仍由原有鼠标路径更新。
        let keys = *input;
        *input = FrameInput {
            mouse_delta: keys.mouse_delta,
            ..FrameInput::default()
        };
        let (eye, way) = self.gaze();
        let near = |(_, pose): &(GunState, Pose)| {
            let center = pose.point_out(station.ring.map(|v| v as f64 + 0.5));
            eye.distance(DVec3::from(center)) <= f64::from(self.player.cfg.reach) + 1.5
        };
        let leave = keys.movement.sneak || self.life.dom.rec().is_dead();
        let Some((gun, pose)) = self.at_gun(station).filter(near).filter(|_| !leave) else {
            notes.push(tr("play.gun.leave"));
            return;
        };
        let target = aim(gun, pose.way_in(way.as_dvec3().to_array()));
        station.wait -= dt;
        if let Some(action) = station.action(gun, target, &keys, notes) {
            if matches!(action, GunAction::Unload) {
                self.dim
                    .spaces
                    .naval_fx
                    .mark_unloading(station.space, station.ring);
            }
            self.push_remote_use(RemoteCmd::Gun(GunOrder {
                space: station.space,
                ring: station.ring,
                action,
            }));
        }
        self.dim.spaces.guns.station = Some(station);
    }

    pub(crate) fn gun_card(&self) -> Option<LookInfo> {
        let station = self.dim.spaces.guns.station?;
        let (gun, pose) = self.at_gun(station)?;
        let he = if gun.breech == 0 {
            station.he
        } else {
            gun.breech == 2
        };
        let target = aim(gun, pose.way_in(self.gaze().1.as_dvec3().to_array()));
        let mut lines = vec![
            shell(gun.heavy, he),
            status(gun),
            angles("play.gun.angles", gun.yaw, gun.pitch),
            angles("play.gun.aim", target.yaw, target.pitch),
        ];
        if target.limited {
            lines.push(tr("play.gun.limit"));
        }
        lines.push(tr(if gun.breech == 0 {
            "play.gun.load"
        } else if gun.left > 0 {
            "play.gun.unload"
        } else {
            "play.gun.control"
        }));
        Some(LookInfo { icon: None, lines })
    }
}
