//! 宿主每步给出的场景，以及从前后两步的姿态推出的参考系。
use mw_motion::Pose;
use mw_physics::{frame_sample_from_pose, FrameSample, PhysicsRegistry, FIXED_DT};
use mw_player::VoxelView;
use mw_ring::RingShape;
use mw_space::{Grid, Placed};
use mw_space_store::{Space, SpaceKey};
use mw_space_walk::SpaceView;
use mw_world::BlockRegistry;

/// 姿态比按速度推出来的位置多挪了这么远，就当作传送，格。
const JUMP: f64 = 2.0;

/// 一个会动的空间在这一步结束时的样子。
#[derive(Clone, Copy)]
pub struct Deck<'a> {
    /// 编号。
    pub key: SpaceKey,
    /// 里面的方块。
    pub view: &'a dyn VoxelView,
    /// 形状和姿态。必须是物理步算出的姿态，不能用画面插值的。
    pub placed: Placed,
    /// 格子坐标里多大范围算在这个空间里，两个对角。
    pub reach: ([f64; 3], [f64; 3]),
    /// 这里的外层重力，格每二次方秒；真空里的空间站填 0。
    pub gravity: [f64; 3],
}

impl<'a> Deck<'a> {
    /// 一座大环：沿环和绕环都没有边，朝外到力场的边缘。
    #[must_use]
    pub fn ring(
        key: SpaceKey,
        view: &'a dyn VoxelView,
        (shape, pose): (RingShape, Pose),
        gravity: [f64; 3],
    ) -> Self {
        let far = f64::INFINITY;
        Self {
            key,
            view,
            placed: Placed {
                grid: Grid::Ring(shape),
                pose,
            },
            reach: ([-far, -1.0, -far], [far, shape.field_leave(), far]),
            gravity,
        }
    }

    /// 一辆载具，`bounds` 是有方块的范围，两头都包含。上方多留几格，跳起来不会被甩在后面。
    #[must_use]
    pub fn craft(
        key: SpaceKey,
        view: &'a dyn VoxelView,
        pose: Pose,
        (lo, hi): ([i32; 3], [i32; 3]),
        gravity: [f64; 3],
    ) -> Self {
        Self {
            key,
            view,
            placed: Placed {
                grid: Grid::Straight,
                pose,
            },
            reach: (
                lo.map(|v| f64::from(v) - 1.0),
                std::array::from_fn(|i| f64::from(hi[i]) + if i == 1 { 4.0 } else { 2.0 }),
            ),
            gravity,
        }
    }

    /// 外层的一点在不在这个空间的范围里。
    #[must_use]
    pub fn covers(&self, at: [f64; 3]) -> bool {
        self.holds(self.placed.point_in(at))
    }

    pub(crate) fn holds(&self, p: [f64; 3]) -> bool {
        (0..3).all(|a| self.reach.0[a] <= p[a] && p[a] <= self.reach.1[a])
    }
}

/// 空间里的方块作为 [`Deck::view`]。受力另算，视图里不带重力方向。
#[must_use]
pub fn deck_view<'a, R: BlockRegistry>(
    space: &'a Space,
    registry: &'a R,
    grid: Grid,
    materials: &'a PhysicsRegistry,
) -> SpaceView<'a, R> {
    SpaceView::new(space, registry, grid, glam::Vec3::ZERO).with_physics(materials)
}

/// 一次最多补几个物理步，与车队一致；卡得再久也只当少走了几步。
const CATCH_UP: u64 = 6;

/// 游戏时间从 `from_ms` 走到 `to_ms`，跨过几个固定物理步。
#[must_use]
pub fn steps_between(from_ms: u64, to_ms: u64) -> u32 {
    let index = |ms: u64| ms.saturating_mul(3) / 25;
    index(to_ms).saturating_sub(index(from_ms)).min(CATCH_UP) as u32
}

/// 这一步的全部场景。
#[derive(Clone, Copy)]
pub struct Stage<'a> {
    /// 附近会动的空间，按编号升序。
    pub decks: &'a [Deck<'a>],
    /// 主世界。没载入的地方应当是实心，免得掉进还没生成的地面。
    pub world: &'a dyn VoxelView,
    /// 材质和配对规则。
    pub materials: &'a PhysicsRegistry,
    /// 主世界的重力，格每二次方秒。
    pub gravity: [f64; 3],
    /// 这一步结束时的游戏时间，毫秒。
    pub now_ms: u64,
    /// 从上一步到现在走了几个固定物理步。
    pub steps: u32,
}

/// 这一步里一个空间怎么动。
pub(crate) struct Frame {
    /// 上一步的姿态。
    pub from: Placed,
    pub to: Placed,
    pub sample: FrameSample,
    /// 悬空时受的外层重力。
    pub gravity: [f64; 3],
}

impl Frame {
    /// 由前后两步的真实姿态得出，整步的速度变化正好等于姿态速度之差。
    /// 第一次见到或刚被传送过的空间没有加速度，不凭空推人。
    pub(crate) fn between(
        from: Option<Placed>,
        to: Placed,
        gravity: [f64; 3],
        stage: &Stage<'_>,
    ) -> Self {
        let dt = f64::from(stage.steps) * FIXED_DT;
        let from = from.filter(|f| {
            let gap = (0..3).map(|a| {
                let mean = (f.pose.velocity[a] + to.pose.velocity[a]) / 2.0;
                (to.pose.at[a] - f.pose.at[a] - mean * dt).abs()
            });
            gap.fold(0.0, f64::max) <= JUMP
        });
        let from = from.unwrap_or(to);
        let rate = |a: [f64; 3], b: [f64; 3]| std::array::from_fn(|i| (b[i] - a[i]) / dt);
        let sample = frame_sample_from_pose(
            stage.now_ms,
            &to.pose,
            gravity,
            rate(from.pose.velocity, to.pose.velocity),
            rate(from.pose.spin, to.pose.spin),
        );
        Self {
            from,
            to,
            sample,
            gravity,
        }
    }
}
