//! 载具作为船体，世界作为地形。

use mw_gunnery::{Hull, HullId, Medium, Pose, Terrain, STEP_HZ};
use mw_space_store::Space;
use mw_world::{coord, delta, BlockAccess, BlockPos, BlockRegistry, Coord, AIR};

/// 某一刻的一辆载具。
pub struct CraftHull<'a> {
    id: HullId,
    space: &'a Space,
    origin: BlockPos,
    pose: Pose,
    step: u64,
    bounds: ([i32; 3], [i32; 3]),
}

impl<'a> CraftHull<'a> {
    /// `pose` 是第 `step` 步时载具空间的姿态，`origin` 是空间里的一格（通常是核心）。
    #[must_use]
    pub fn new(id: u64, space: &'a Space, origin: BlockPos, pose: Pose, step: u64) -> Self {
        let mut lo = [i32::MAX; 3];
        let mut hi = [i32::MIN; 3];
        for (p, _) in space.cells() {
            let c = [
                delta(p.x, origin.x),
                delta(p.y, origin.y),
                delta(p.z, origin.z),
            ];
            for a in 0..3 {
                lo[a] = lo[a].min(c[a]);
                hi[a] = hi[a].max(c[a] + 1);
            }
        }
        let corner = [origin.x, origin.y, origin.z].map(|v| v as f64);
        let pose = pose.carry(&Pose {
            at: corner,
            ..Pose::REST
        });
        Self {
            id: HullId(id),
            space,
            origin,
            pose,
            step,
            bounds: (lo, hi),
        }
    }

    /// 复用车队在方块变化时更新的包围盒（两头都含）。局部原点与附着空间原点重合。
    #[must_use]
    pub fn cached(
        id: u64,
        space: &'a Space,
        pose: Pose,
        step: u64,
        (lo, hi): ([i32; 3], [i32; 3]),
    ) -> Self {
        Self {
            id: HullId(id),
            space,
            origin: BlockPos::new(0, 0, 0),
            pose,
            step,
            bounds: (lo, hi.map(|v| v.saturating_add(1))),
        }
    }

    /// 船体局部格换回载具空间。
    #[must_use]
    pub fn cell(&self, local: [i32; 3]) -> BlockPos {
        BlockPos::new(
            self.origin.x + coord(local[0]),
            self.origin.y + coord(local[1]),
            self.origin.z + coord(local[2]),
        )
    }

    /// 载具空间里的原点。
    #[must_use]
    pub const fn origin(&self) -> BlockPos {
        self.origin
    }
}

impl Hull for CraftHull<'_> {
    fn id(&self) -> HullId {
        self.id
    }

    /// 同一次推进里按匀速平移外推；转动留到下一次取姿态时更新。
    fn pose(&self, step: u64) -> Pose {
        let t = (step as f64 - self.step as f64) / f64::from(STEP_HZ);
        Pose {
            at: [0, 1, 2].map(|a| self.pose.at[a] + self.pose.velocity[a] * t),
            ..self.pose
        }
    }

    fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        self.bounds
    }

    fn solid(&self, cell: [i32; 3]) -> bool {
        self.space.get(self.cell(cell)) != AIR
    }
}

/// 只读世界当地形。没加载的地方当空气。
pub struct Land<'a, W: ?Sized, R: ?Sized> {
    /// 方块来源。
    pub world: &'a W,
    /// 方块表。
    pub registry: &'a R,
}

impl<W: BlockAccess + ?Sized, R: BlockRegistry + ?Sized> Terrain for Land<'_, W, R> {
    fn medium(&self, cell: [Coord; 3]) -> Medium {
        let Some(id) = self.world.block(BlockPos::new(cell[0], cell[1], cell[2])) else {
            return Medium::Air;
        };
        if self.registry.fluid_class(id) == Some(mw_world::FluidClass::Water) {
            Medium::Water
        } else if self.registry.is_solid(id) || self.registry.is_liquid(id) {
            Medium::Solid
        } else {
            Medium::Air
        }
    }
}
