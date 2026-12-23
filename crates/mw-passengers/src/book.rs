//! 台账里的个体与名册之间的换算，单机和服务端共用。
use crate::body::Build;
use crate::roll::{Place, Walker};
use mw_coord::Coord;
use mw_transport::{BOAT_KIND, CART_KIND, MOUNT_KIND};

/// 交还以后隔多久才重新自己走动，毫秒。
pub const REST_MS: u64 = 500;

/// 该种类在会动的甲板上是否允许玩家骑乘（小船与坐骑可骑，矿车除外）。
#[must_use]
pub fn rideable_on_deck(kind: &str) -> bool {
    matches!(kind, BOAT_KIND | MOUNT_KIND)
}

/// 敌怪和工作犬在甲板上只站着，不追人；没人开的小载具从不自己走。
fn strolls(kind: &str) -> bool {
    let still = [BOAT_KIND, CART_KIND, MOUNT_KIND].contains(&kind);
    !still && !kind.starts_with("base:mob_") && kind != "base:fauna_work_hound"
}

impl Walker {
    /// 台账里的一条记录：编号、种类、`[半宽, 高]`（毫米）、自己走动的速度（毫米每秒）和位姿。
    /// 工程单位按自己的路线飞和开，不受甲板带动，返回 `None`。
    #[must_use]
    pub fn of(id: u64, kind: &str, size: [i32; 2], speed: i32, place: Place) -> Option<Self> {
        let [radius, height] = size.map(|v| v as f32 / 1_000.0);
        (!kind.starts_with("base:crew_")).then(|| Self {
            id,
            build: Build { radius, height },
            speed_mm_s: if strolls(kind) { i64::from(speed) } else { 0 },
            place,
        })
    }
}

impl Place {
    /// 台账里的毫米位置、毫米每秒速度和朝向。
    #[must_use]
    pub fn from_mm(at: [Coord; 3], velocity: [i32; 3], yaw_mdeg: i32) -> Self {
        Self {
            at: at.map(|v| v as f64 / 1_000.0),
            velocity: velocity.map(|v| f64::from(v) / 1_000.0),
            yaw_mdeg,
        }
    }

    /// 写回台账的毫米位置和毫米每秒速度。
    #[must_use]
    pub fn mm(&self) -> ([Coord; 3], [i32; 3]) {
        (
            self.at.map(|v| (v * 1_000.0).round() as Coord),
            self.velocity.map(|v| (v * 1_000.0).round() as i32),
        )
    }
}
