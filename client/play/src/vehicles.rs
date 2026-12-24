//! 载具：放置、上下车、驾驶与收回。运动规则在 `mw-transport`，这里只接线。
//!
//! 小船与矿车是底座生物台账里的常驻个体，位姿即存档；速度只在内存里。
//! 乘坐不存档：读档后玩家站在原处，载具停在旁边。

use crate::game::VoxelGame;
use crate::output::FrameOutput;
use crate::survival::{Mode, Survival};
use glam::{DVec3, Vec3};
use motion::{advance, Motion, Rails};
use mw_items::ItemStack;
use mw_player::CellVec;
use mw_player::{FrameInput, WorldView};
use mw_runtime::{ActorPose, ActorSpec, Residency};
use mw_transport::{
    flip_yaw, item_of, Boat, Cart, Mount, Wagon, BOAT_HALF_WIDTH_MM, BOAT_HEIGHT_MM,
    CART_HALF_WIDTH_MM, CART_HEIGHT_MM, MOUNT_HALF_WIDTH_MM, MOUNT_HEIGHT_MM,
};
use mw_world::Coord;
use std::collections::BTreeMap;

pub(crate) mod motion;
mod place;
pub use mw_transport::{
    BOAT_ITEM, BOAT_KIND, CART_ITEM, CART_KIND, MOUNT_HOST_KIND, MOUNT_KIND, SADDLE_ITEM,
};
pub(crate) use place::{dismount_spot, place_spot, vehicle_use};
mod ride;

/// 画船用的方块贴图。
pub(crate) const BOAT_TILE: &str = "base:planks";
/// 画矿车用的方块贴图。
pub(crate) const CART_TILE: &str = "base:cobble";
pub(crate) const BOAT_SPEC: ActorSpec = ActorSpec {
    half_width_mm: BOAT_HALF_WIDTH_MM,
    height_mm: BOAT_HEIGHT_MM,
    speed_mm_s: 0,
    residency: Residency::Persistent,
};
pub(crate) const CART_SPEC: ActorSpec = ActorSpec {
    half_width_mm: CART_HALF_WIDTH_MM,
    height_mm: CART_HEIGHT_MM,
    speed_mm_s: 0,
    residency: Residency::Persistent,
};

/// 画坐骑用的方块贴图。
pub(crate) const MOUNT_TILE: &str = "base:dirt";
pub(crate) const MOUNT_SPEC: ActorSpec = ActorSpec {
    half_width_mm: MOUNT_HALF_WIDTH_MM,
    height_mm: MOUNT_HEIGHT_MM,
    speed_mm_s: 0,
    residency: Residency::Persistent,
};

/// 乘坐时视点比脚底高多少。
pub(crate) const SEAT_EYE: f32 = 1.1;

#[derive(Default)]
pub(crate) struct Vehicles {
    pub(crate) riding: Option<u64>,
    /// 上一帧潜行键是否按着：按下的那一下才下车。
    pub(crate) sneak_down: bool,
    /// 上一帧后退键是否按着：停住的矿车按下的那一下才掉头。
    back_down: bool,
    /// 各载具的运动状态，按实体编号。
    motions: BTreeMap<u64, Motion>,
    /// 联机时刚下来的那辆停在哪，服务端的消息跟上之前照这个摆。
    pub(crate) parked: Option<crate::remote::parked::Parked>,
    /// 联机时自己坐的那辆从服务端的名单里不见了多久，秒。
    pub(crate) unseen: Option<f32>,
    /// 自己坐的载具这一帧的水平速度，下车时带着走。
    carried: Vec3,
}

fn pose(m: &Motion) -> ActorPose {
    ActorPose {
        pos_mm: m.pos().to_array().map(|v| (v * 1000.0).round() as Coord),
        // 速度留零：台账的被动推进不该再挪动载具。
        vel_mm_s: [0; 3],
        yaw_mdeg: (flip_yaw(m.yaw()).to_degrees() * 1000.0).round() as i32 % 360_000,
    }
}

impl VoxelGame {
    /// 正在乘坐的载具实体编号。
    pub fn riding(&self) -> Option<u64> {
        self.vehicles.riding
    }

    /// 在 `feet` 放一条船（`yaw` 按玩家朝向），返回实体编号。联机时返回 `None`。
    pub fn spawn_boat(&mut self, feet: impl Into<DVec3>, yaw: f32) -> Option<u64> {
        self.spawn_vehicle(BOAT_KIND, Motion::Boat(Boat::new(feet, yaw)))
    }

    /// 在 `cell` 这段铁轨上放一辆矿车；那里不是铁轨或在联机时返回 `None`。
    pub fn spawn_cart(&mut self, cell: CellVec, yaw: f32) -> Option<u64> {
        let at = cell.as_dvec3() + DVec3::new(0.5, f64::from(mw_transport::RAIL_TOP), 0.5);
        let cart = Cart::at(&Rails(self), at, yaw)?;
        self.spawn_vehicle(CART_KIND, Motion::Cart(Wagon::Railed(cart)))
    }

    /// 在 `feet` 放一只上好鞍的坐骑（`yaw` 按玩家朝向）。联机时返回 `None`。
    pub fn spawn_mount(&mut self, feet: impl Into<DVec3>, yaw: f32) -> Option<u64> {
        self.spawn_vehicle(MOUNT_KIND, Motion::Mount(Mount::new(feet, yaw)))
    }

    fn spawn_vehicle(&mut self, kind: &str, m: Motion) -> Option<u64> {
        let id = self.spawn_actor_kind(kind, pose(&m).pos_mm, None)?;
        self.dim.actors.set_actor_next_turn_ms(id, u64::MAX);
        self.dim.actors.set_actor_pose(id, pose(&m));
        self.vehicles.motions.insert(id, m);
        Some(id)
    }

    /// 坐上 `id` 号载具。
    pub fn board(&mut self, id: u64) -> bool {
        if self.refuse_on_deck(id) || self.motion(id).is_none() {
            return false;
        }
        if self.remote_life.is_some() {
            self.vehicles.parked = None;
            self.push_remote_boat(crate::remote::boat::BOARD, id);
        }
        self.vehicles.riding = Some(id);
        self.vehicles.carried = Vec3::ZERO;
        // 上车那一下可能正按着潜行或后退，要松开再按才算。
        self.vehicles.sneak_down = true;
        self.vehicles.back_down = true;
        // 坐骑听缰绳：上去时转到骑手看的方向。
        let look = self.player.look.yaw;
        if let Some(Motion::Mount(m)) = self.vehicles.motions.get_mut(&id) {
            m.yaw = look;
        }
        if self.board_on_deck(id) {
            return true;
        }
        if let Some(m) = self.motion(id) {
            self.player.teleport(m.seat());
            self.player.set_seat(Some((m.seat(), SEAT_EYE)));
        }
        true
    }

    /// 下车，站到旁边的干地上；四周没有落脚处就站在载具上方。
    pub fn dismount(&mut self) {
        let Some(id) = self.vehicles.riding.take() else {
            return;
        };
        self.player.set_seat(None);
        if self.remote_life.is_some() {
            self.push_remote_boat(crate::remote::boat::LEAVE, id);
        }
        if self.dismount_on_deck(id) {
            return;
        }
        let Some(m) = self.motion(id) else { return };
        self.park_remote(id, pose(&m));
        let (pos, yaw) = (m.pos(), m.yaw());
        let carried = std::mem::take(&mut self.vehicles.carried);
        let view = WorldView::new(self.dim.streamer.world(), &*self.registry);
        let fallback_h = BOAT_SPEC.height_mm as f32 / 1000.0;
        self.player
            .teleport(place::dismount_spot(&view, pos, yaw, fallback_h));
        self.player.body.vel = carried;
    }

    /// 载具的当前状态：内存里没有就按台账位姿补一份静止的。
    fn motion(&mut self, id: u64) -> Option<Motion> {
        let rec = self.actor_record(id)?;
        let kind = self.dim.actors.kind_name(rec.kind)?.to_owned();
        item_of(&kind)?;
        if let Some(m) = self.vehicles.motions.get(&id) {
            return Some(*m);
        }
        let pos = DVec3::from(rec.pose.pos_mm.map(|v| v as f64 / 1000.0));
        let yaw = flip_yaw((rec.pose.yaw_mdeg as f32 / 1000.0).to_radians());
        let m = if kind == CART_KIND {
            Motion::Cart(Wagon::at(&Rails(self), pos, yaw))
        } else if kind == MOUNT_KIND {
            Motion::Mount(Mount::new(pos, yaw))
        } else {
            Motion::Boat(Boat::new(pos, yaw))
        };
        self.vehicles.motions.insert(id, m);
        Some(m)
    }
}
