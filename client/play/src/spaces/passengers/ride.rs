//! 在会动的甲板上上下坐骑和小船，并在骑乘期间同步甲板局部座位与转向输入。

use super::super::{SpaceHost, Stash};
use crate::game::VoxelGame;
use crate::vehicles::SEAT_EYE;
use glam::{DVec3, Vec3};
use mw_passengers::deck_view;
use mw_player::{Carried, FrameInput, Look};
use mw_space::{Grid, Placed};
use mw_space_store::SpaceKey;
use mw_space_walk::{ring_shape_of, Rider};
use mw_transport::{
    flip_yaw, BoatParams, MountParams, BOAT_HEIGHT_MM, BOAT_KIND, BOAT_SEAT_UP, MOUNT_HEIGHT_MM,
    MOUNT_SEAT_UP,
};
use std::f32::consts::TAU;

/// 载具坐标 `-z` 此刻在主世界的偏航角，按玩家视角约定。
fn deck_north(placed: &Placed) -> f32 {
    let [x, _, z] = placed.pose.way_out([0.0, 0.0, -1.0]);
    (x as f32).atan2(-z as f32)
}

impl SpaceHost {
    /// 将玩家置于 `key` 的甲板局部脚底位置并保持局部视角连续。
    pub(super) fn put_on_deck(
        &mut self,
        key: SpaceKey,
        local_feet: DVec3,
        player_look: Look,
        now_ms: u64,
    ) {
        let Some(placed) = self.seen(key, now_ms) else {
            return;
        };
        let look = if self.rider.current() == Some(key) {
            if let Some(stash) = self.stash {
                match stash.shown {
                    Some(shown) => Look {
                        yaw: stash.inner.look.yaw + (player_look.yaw - shown.look.yaw),
                        pitch: stash.inner.look.pitch + (player_look.pitch - shown.look.pitch),
                    },
                    None => stash.inner.look,
                }
            } else {
                player_look
            }
        } else {
            Look {
                yaw: (player_look.yaw - deck_north(&placed)).rem_euclid(TAU),
                pitch: player_look.pitch,
            }
        };
        self.rider = Rider::inside(key, placed);
        self.stash = Some(Stash {
            inner: Carried {
                pos: local_feet,
                previous: local_feet,
                vel: Vec3::ZERO,
                look,
            },
            shown: None,
            on_ground: true,
            crouching: false,
        });
    }
}

impl VoxelGame {
    fn deck_vehicle_now_ms(&self) -> u64 {
        if self.remote_life.is_some() {
            self.remote_space_ms()
        } else {
            self.dim.simulation.now_ms()
        }
    }

    /// 该载具此刻站在哪块甲板上：`SpaceKey`、局部脚底、局部朝向（玩家视角弧度）、种类与姿态。
    fn deck_vehicle(&self, id: u64) -> Option<(SpaceKey, [f64; 3], f32, &str, Placed)> {
        let rec = self.actor_record(id)?;
        let kind = self.dim.actors.kind_name(rec.kind)?;
        let now_ms = self.deck_vehicle_now_ms();
        let (key, at, yaw_player) = if self.remote_life.is_some() {
            let s = self.dim.spaces.riders.0.get(&id)?;
            (s.space, s.at.to_array(), flip_yaw(s.yaw as f32))
        } else {
            let (key, at, yaw_mdeg) = self.dim.actors.crew.aboard(id)?;
            (key, at, flip_yaw((yaw_mdeg as f32 / 1_000.0).to_radians()))
        };
        let placed = self.dim.spaces.seen(key, now_ms)?;
        Some((key, at, yaw_player, kind, placed))
    }

    /// 刚上甲板上的坐骑或船：把玩家放进甲板坐标系并坐到座位上。
    pub(crate) fn board_on_deck(&mut self, id: u64) -> bool {
        let Some((key, at, yaw_player, kind, _)) = self.deck_vehicle(id) else {
            return false;
        };
        let seat_up = if kind == BOAT_KIND {
            BOAT_SEAT_UP
        } else {
            MOUNT_SEAT_UP
        };
        let _ = yaw_player;
        let local_seat = DVec3::new(at[0], at[1] + f64::from(seat_up), at[2]);
        let now_ms = self.deck_vehicle_now_ms();
        let look = self.player.look;
        self.dim.spaces.put_on_deck(key, local_seat, look, now_ms);
        self.player.set_seat(Some((local_seat, SEAT_EYE)));
        true
    }

    /// 正在甲板上骑乘时，每帧同步座位与转向输入；返回 `true` 表示已按甲板方式处理。
    pub(crate) fn sync_deck_ride(&mut self, id: u64, input: &mut FrameInput, dt: f32) -> bool {
        let Some((key, at, mut yaw_player, kind, _)) = self.deck_vehicle(id) else {
            return false;
        };
        let boat = kind == BOAT_KIND;
        let seat_up = if boat { BOAT_SEAT_UP } else { MOUNT_SEAT_UP };
        if self.remote_life.is_none() {
            let (turn_rate, fwd_speed, back_speed) = if boat {
                let p = BoatParams::default();
                (p.turn_rate, p.land_speed, p.land_speed)
            } else {
                let p = MountParams::default();
                (p.turn_rate, p.speed, p.back_speed)
            };
            let turn = input.movement.right.clamp(-1.0, 1.0);
            let throttle = input.movement.forward.clamp(-1.0, 1.0);
            if turn != 0.0 || throttle != 0.0 {
                yaw_player = (yaw_player + turn * turn_rate * dt).rem_euclid(TAU);
                let top = if throttle >= 0.0 {
                    fwd_speed
                } else {
                    back_speed
                };
                let (s, c) = yaw_player.sin_cos();
                let pace = [
                    f64::from(s * throttle * top),
                    f64::from(-c * throttle * top),
                ];
                let actor_yaw = (flip_yaw(yaw_player).to_degrees() * 1_000.0).round() as i32;
                self.dim
                    .actors
                    .crew
                    .set_steer(id, Some((pace, actor_yaw.rem_euclid(360_000))));
            } else {
                self.dim.actors.crew.set_steer(id, None);
            }
        }
        let local_seat = DVec3::new(at[0], at[1] + f64::from(seat_up), at[2]);
        let now_ms = self.deck_vehicle_now_ms();
        let look = self.player.look;
        self.dim.spaces.put_on_deck(key, local_seat, look, now_ms);
        self.player.set_seat(Some((local_seat, SEAT_EYE)));
        input.movement = Default::default();
        input.sprint_pressed = false;
        true
    }

    /// 在甲板上下车：在甲板坐标系里找旁边的落脚处，避免掉回主世界。
    pub(crate) fn dismount_on_deck(&mut self, id: u64) -> bool {
        let Some((key, at, yaw_player, kind, _)) = self.deck_vehicle(id) else {
            return false;
        };
        let height = if kind == BOAT_KIND {
            BOAT_HEIGHT_MM
        } else {
            MOUNT_HEIGHT_MM
        };
        if self.remote_life.is_none() {
            self.dim.actors.crew.set_steer(id, None);
        }
        let pos = DVec3::from_array(at);
        let grid = if self.dim.spaces.rings.contains_key(&key) {
            self.dim
                .spaces
                .spaces
                .get(key)
                .map(|s| Grid::Ring(ring_shape_of(s)))
        } else {
            Some(Grid::Straight)
        };
        let fallback_h = height as f32 / 1_000.0;
        let land = self
            .dim
            .spaces
            .spaces
            .get(key)
            .zip(grid)
            .map(|(space, grid)| {
                let view = deck_view(space, &*self.registry, grid, &self.physics);
                crate::vehicles::dismount_spot(&view, pos, yaw_player, fallback_h)
            });
        let feet = land.unwrap_or(pos + DVec3::Y * f64::from(fallback_h));
        let now_ms = self.deck_vehicle_now_ms();
        let look = self.player.look;
        self.dim.spaces.put_on_deck(key, feet, look, now_ms);
        self.player.teleport(feet);
        self.player.body.vel = Vec3::ZERO;
        true
    }
}
