//! 附近的炮塔、在飞弹和短时落点。读取不消费事件，两位玩家能看到同一次命中。

use crate::authority::state::AuthorityState;
use mw_gun_deck::{GunFrame, GunState, Shot};
use mw_gunnery::{Ammo, Breech, Caliber};
use mw_session::PlayerId;

impl AuthorityState {
    pub(in crate::authority) fn gun_frame(&self, player: PlayerId) -> GunFrame {
        let guns = &self.decks.guns;
        let mut frame = GunFrame {
            dim: self.route.cur_dim.as_str().to_owned(),
            step: guns.rules.step(),
            ..GunFrame::default()
        };
        let Some(eye) = self.player_feet(player) else {
            return frame;
        };
        let near = |at: [f64; 3]| {
            let [x, y, z] = at.map(|v| v.floor() as mw_world::Coord);
            (0..3).all(|i| (eye[i] - at[i]).abs() <= 1024.0)
                && self
                    .grants
                    .allowed(player, mw_world::BlockPos::new(x, y, z).chunk())
        };
        for (&key, seats) in &guns.seats {
            if seats.ids.is_empty() {
                continue;
            }
            let Some(fleet) = self.decks.yard.as_ref().map(|y| &y.fleet) else {
                break;
            };
            let Some(pose) = fleet.pose(key) else {
                continue;
            };
            if fleet.status(key).is_none() {
                continue;
            }
            for (&ring, &id) in &seats.ids {
                if !near(pose.point_out(ring.map(|v| v as f64 + 0.5))) {
                    continue;
                }
                let Some(t) = guns.rules.turret(id) else {
                    continue;
                };
                let left = match t.breech {
                    Breech::Loading { left, .. } => left,
                    _ => 0,
                };
                let breech = match t.chambered().map(|r| r.ammo) {
                    None => 0,
                    Some(Ammo::Ap) => 1,
                    Some(Ammo::He) => 2,
                };
                frame.turrets.push(GunState {
                    space: key.0,
                    ring,
                    yaw: t.yaw,
                    pitch: t.pitch,
                    breech,
                    left,
                    heavy: t.mount.caliber() == Caliber::Heavy,
                    facing: t.mount.facing().yaw(),
                    barrel: t.mount.barrel(),
                });
                if frame.turrets.len() == 1024 {
                    break;
                }
            }
            if frame.turrets.len() == 1024 {
                break;
            }
        }
        frame.shells = guns
            .rules
            .shells()
            .filter_map(|(id, round, flight)| {
                let at = flight.at.from_origin([0.0; 3]);
                near(at).then_some(Shot {
                    id: id.0,
                    at,
                    velocity: flight.velocity,
                    heavy: round.caliber == Caliber::Heavy,
                })
            })
            .take(512)
            .collect();
        frame.events = guns.events.iter().filter(|e| near(e.at)).copied().collect();
        frame
    }
}
