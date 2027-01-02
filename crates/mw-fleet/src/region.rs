//! 一片区域的物理：物理用单精度算，离原点太远就不准，所以每片区域有自己的整数原点。
//!
//! 进出这里的姿态都是世界坐标，减原点、加原点只在这一个文件里做。
use crate::catalog::Catalog;
use crate::ground::Land;
use mw_motion::Pose;
use mw_vehicle::{CraftId, Event, Grid, OriginAndCenter, Refuse, RingDeck, Tune, World as Physics};
use mw_world::{delta3, BlockAccess, BlockPos, ChunkPos, Coord, CHUNK_SIZE};

/// 离区域原点水平多少格以内留在这片区域。这么远时位置还能分清 1/256 格。
pub(crate) const REACH: f64 = 32_768.0;
/// 原点落在这么多格的整数倍上，和区块边界对齐。
const SNAP: f64 = 1024.0;
/// 地形变化离原点再远就和这片区域无关，格。
const BEYOND: i32 = 1 << 20;

/// 一片区域。
pub(crate) struct Region {
    pub physics: Physics,
    origin: [Coord; 3],
}

impl Region {
    /// 原点在世界原点的区域。
    pub fn new(dt: f32, tune: Tune) -> Self {
        Self {
            physics: Physics::new(dt, tune),
            origin: [0; 3],
        }
    }

    /// 原点挪到 `at` 附近。只能在区域空着、还没装过地形时用。
    pub fn around(mut self, at: [f64; 3]) -> Self {
        // 往零取整，原点不会超出世界边界。高度不挪：世界没有那么高。
        let snap = |v: f64| ((v / SNAP).trunc() * SNAP) as Coord;
        self.origin = [snap(at[0]), 0, snap(at[2])];
        self
    }

    /// 离原点水平多远，两轴取大的。
    pub fn away(&self, at: [f64; 3]) -> f64 {
        let [x, _, z] = self.inward(at);
        x.abs().max(z.abs())
    }

    fn inward(&self, at: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| at[i] - self.origin[i] as f64)
    }

    /// 区域里的点换成世界坐标。
    pub fn outward(&self, at: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| at[i] + self.origin[i] as f64)
    }

    fn inner(&self, pose: &Pose) -> Pose {
        Pose {
            at: self.inward(pose.at),
            ..*pose
        }
    }

    /// 区域里的一格换成世界的一格。超出世界时没有。
    pub fn block(&self, at: mw_vehicle::Cell3) -> Option<BlockPos> {
        crate::ground::out(self.origin, at)
    }

    pub fn add(&mut self, grid: Grid, pose: &Pose, loose: bool) -> Result<CraftId, Refuse> {
        let pose = self.inner(pose);
        if loose {
            self.physics.add_loose(grid, &pose)
        } else {
            self.physics.add(grid, &pose)
        }
    }

    pub fn pose(&self, id: CraftId) -> Option<Pose> {
        let pose = self.physics.pose(id)?;
        Some(Pose {
            at: self.outward(pose.at),
            ..pose
        })
    }

    pub fn set_pose(&mut self, id: CraftId, pose: &Pose) -> Result<(), Refuse> {
        self.physics.set_pose(id, &self.inner(pose))
    }

    pub fn origin_and_center(&self, id: CraftId) -> Option<OriginAndCenter> {
        let s = self.physics.origin_and_center(id)?;
        Some(OriginAndCenter {
            origin: self.outward(s.origin),
            center: self.outward(s.center),
            ..s
        })
    }

    pub fn set_ring_decks(&mut self, decks: &[RingDeck]) {
        let near = |deck: &RingDeck| RingDeck {
            pose: self.inner(&deck.pose),
            ..deck.clone()
        };
        let decks = decks.iter().map(near).collect();
        self.physics.set_ring_decks(decks);
    }

    /// 世界的一格变了。
    pub fn ground_changed(&mut self, at: BlockPos) {
        let near = delta3([at.x, at.y, at.z], self.origin);
        if near
            .iter()
            .all(|v| v.unsigned_abs() < BEYOND.unsigned_abs())
        {
            self.physics.ground_changed(near);
        }
    }

    /// 整块地形装入或卸载了。
    pub fn ground_chunk_changed(&mut self, pos: ChunkPos) {
        let origin = pos.origin();
        let near = delta3([origin.x, origin.y, origin.z], self.origin);
        if near
            .iter()
            .all(|v| v.unsigned_abs() < BEYOND.unsigned_abs())
        {
            self.physics
                .ground_chunk_changed(near.map(|v| v.div_euclid(CHUNK_SIZE)));
        }
    }

    /// 地形事件流水溢出后重装所有已装入的块。
    pub fn ground_reset(&mut self) {
        self.physics.ground_reset();
    }

    /// 只叫醒附近的载具，不重装地形碰撞体（例如液体变化）。
    pub fn wake_ground(&mut self, at: BlockPos) {
        let near = delta3([at.x, at.y, at.z], self.origin);
        if near
            .iter()
            .all(|v| v.unsigned_abs() < BEYOND.unsigned_abs())
        {
            self.physics.wake(near, 4.0);
        }
    }

    pub fn step(&mut self, world: &dyn BlockAccess, catalog: &Catalog) -> Vec<Event> {
        self.physics.step(&Land {
            world,
            catalog,
            origin: self.origin,
            chunks: std::array::from_fn(|_| Default::default()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::cell;

    #[test]
    fn origin_follows_the_place_and_never_passes_it() {
        for x in [-2.0e9, -5000.5, 0.0, 700.0, 1024.0, 2.0e9] {
            let r = Region::new(0.1, Tune::default()).around([x, 90.0, -x]);
            assert!(r.away([x, 0.0, -x]) < SNAP);
            assert!((r.origin[0] as f64).abs() <= x.abs());
            assert_eq!(r.origin[1], 0);
            assert_eq!(cell(r.block([0; 3]).unwrap()), delta3(r.origin, [0; 3]));
            assert_eq!(r.outward(r.inward([x, 3.25, -x])), [x, 3.25, -x]);
        }
    }
}
