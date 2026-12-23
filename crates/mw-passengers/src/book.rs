//! 台账里的个体与名册之间的换算，单机和服务端共用。
use crate::body::Build;
use crate::roll::{Place, Walker};
use mw_coord::Coord;
use mw_runtime::{ActorPose, ActorRecord, ActorSpec};
use mw_transport::{BOAT_KIND, CART_KIND, MOUNT_KIND};

/// 交还以后隔多久才重新自己走动，毫秒。
pub const REST_MS: u64 = 500;

/// 敌怪和工作犬在甲板上只站着，不追人；没人开的小载具从不自己走。
fn strolls(kind: &str) -> bool {
    let still = [BOAT_KIND, CART_KIND, MOUNT_KIND].contains(&kind);
    !still && !kind.starts_with("base:mob_") && kind != "base:fauna_work_hound"
}

impl Walker {
    /// 台账里的一条记录。工程单位按自己的路线飞和开，不受甲板带动，返回 `None`。
    #[must_use]
    pub fn of(record: &ActorRecord, kind: &str, spec: &ActorSpec) -> Option<Self> {
        let speed = i64::from(spec.speed_mm_s);
        (!kind.starts_with("base:crew_")).then(|| Self {
            id: record.id,
            build: Build {
                radius: spec.half_width_mm as f32 / 1_000.0,
                height: spec.height_mm as f32 / 1_000.0,
            },
            speed_mm_s: if strolls(kind) { speed } else { 0 },
            place: Place::of(&record.pose),
        })
    }
}

impl Place {
    /// 台账里的位姿。
    #[must_use]
    pub fn of(p: &ActorPose) -> Self {
        Self {
            at: p.pos_mm.map(|v| v as f64 / 1_000.0),
            velocity: p.vel_mm_s.map(|v| f64::from(v) / 1_000.0),
            yaw_mdeg: p.yaw_mdeg,
        }
    }

    /// 写回台账的位姿。
    #[must_use]
    pub fn pose(&self) -> ActorPose {
        ActorPose {
            pos_mm: self.at.map(|v| (v * 1_000.0).round() as Coord),
            vel_mm_s: self.velocity.map(|v| (v * 1_000.0).round() as i32),
            yaw_mdeg: self.yaw_mdeg,
        }
    }
}
