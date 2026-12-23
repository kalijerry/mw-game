//! 公开数据结构、物理阈值常量与事件类型。
use crate::math::{add, sub};
use mw_motion::Pose;
use mw_physics::{leave_frame, FrameSample, MaterialDef, PhysicsRegistry};
use mw_space::{Mover, Placed};
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos};
use std::fmt;

/// 触发重力方块脱离的最小有效局部加速度（格/秒²）；低于此值视为失重悬停。
pub const MIN_TRIGGER_ACCEL: f64 = 0.05;

/// 单个空间下落体允许包含的最大方块格数。
pub const MAX_CLUSTER_CELLS: usize = 512;

/// 单个附着空间内允许并发存在的最大下落体数量。
pub const MAX_BODIES_PER_SPACE: usize = 128;

/// 连续受压且相对静止多少个 120 Hz 物理步后落定回写宿主空间（8 步 ≈ 66.7 ms）。
pub const REST_STEPS_TO_SETTLE: u16 = 8;

/// 单次 [`crate::SpaceFall::advance_space_to`] 最多补算的 120 Hz 步数（24 步 = 200 ms）。
pub const MAX_STEPS_PER_ADVANCE: u64 = 24;

/// 默认重力方块物理材质（砂砾/沙类）。
pub const DEFAULT_FALLING_MATERIAL: MaterialDef = MaterialDef {
    static_friction: 0.75,
    kinetic_friction: 0.60,
    restitution: 0.0,
};

/// 默认支撑表面物理材质（未提供 `PhysicsRegistry` 时回退）。
pub const DEFAULT_SURFACE_MATERIAL: MaterialDef = MaterialDef {
    static_friction: 0.90,
    kinetic_friction: 0.75,
    restitution: 0.0,
};

/// 下落体中的一个方块成员（相对锚点的整数格偏移）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BodyCell {
    /// 相对下落体锚点的整数格偏移 `[dx, dy, dz]`。
    pub offset: [i32; 3],
    /// 方块编号。
    pub block: BlockId,
}

/// 附着空间内正在按真实物理运动的重力方块（单格或整列）。
#[derive(Clone, Debug, PartialEq)]
pub struct FallingBody {
    /// 确定性递增编号。
    pub id: u64,
    /// 所属宿主空间。
    pub host: SpaceKey,
    /// 锚点最小角在宿主空间局部格子坐标中的位置（双精度，格）。
    pub pos: [f64; 3],
    /// 相对宿主空间当地正交基底的速度（格/秒）。
    pub vel: [f64; 3],
    /// 组成该下落体的全部方块成员（非空、按偏移排序）。
    pub cells: Vec<BodyCell>,
    /// 连续受压且满足停稳条件的 120 Hz 步数。
    pub rest_steps: u16,
    /// 最近一步提供受压支撑的表面外法线（局部格子单位轴方向）。
    pub last_normal: Option<[i32; 3]>,
}

impl FallingBody {
    /// 下落体总质量（按格数计，每格 1.0 单位质量，确保与质量无关的自由落体一致）。
    #[must_use]
    pub fn mass(&self) -> f64 {
        (self.cells.len().max(1)) as f64
    }

    /// 局部格子坐标中的质心相对锚点偏移（每格中心在 `offset + 0.5`）。
    #[must_use]
    pub fn local_com_offset(&self) -> [f64; 3] {
        if self.cells.is_empty() {
            return [0.5, 0.5, 0.5];
        }
        let mut sum = [0.0; 3];
        for c in &self.cells {
            for (slot, &off) in sum.iter_mut().zip(&c.offset) {
                *slot += f64::from(off) + 0.5;
            }
        }
        let n = self.cells.len() as f64;
        [sum[0] / n, sum[1] / n, sum[2] / n]
    }

    /// 质心在宿主空间局部格子坐标中的位置。
    #[must_use]
    pub fn center_of_mass(&self) -> [f64; 3] {
        add(self.pos, self.local_com_offset())
    }

    /// 下落体当前在宿主空间局部格子坐标中的包围盒 `(min, max)`。
    #[must_use]
    pub fn aabb(&self) -> ([f64; 3], [f64; 3]) {
        let mut lo = [i32::MAX; 3];
        let mut hi = [i32::MIN; 3];
        for c in &self.cells {
            for i in 0..3 {
                lo[i] = lo[i].min(c.offset[i]);
                hi[i] = hi[i].max(c.offset[i]);
            }
        }
        if self.cells.is_empty() {
            return (self.pos, add(self.pos, [1.0; 3]));
        }
        (
            [0, 1, 2].map(|i| self.pos[i] + f64::from(lo[i])),
            [0, 1, 2].map(|i| self.pos[i] + f64::from(hi[i] + 1)),
        )
    }

    /// 换算到外层世界的姿态（用于渲染绘制与越界离舱交接）。
    ///
    /// 经 [`mw_physics::leave_frame`] 叠加且只叠加一次 `Pose::surface_velocity`。
    #[must_use]
    pub fn world_pose(&self, placed: &Placed) -> Pose {
        let local_com = self.local_com_offset();
        let com = add(self.pos, local_com);
        let outer = leave_frame(
            placed,
            Mover {
                at: com,
                velocity: self.vel,
            },
        );
        let turn = placed.turn_at(com);
        let at = sub(outer.at, turn.apply(local_com));
        Pose {
            at,
            turn,
            velocity: outer.velocity,
            spin: [0.0; 3],
        }
    }
}

/// 推进单个附着空间时由宿主提供的实时参考系与环境参数。
#[derive(Clone, Copy, Debug)]
pub struct SpaceEnv<'a> {
    /// 宿主空间当前物理步的形状与姿态（严禁使用渲染插值姿态）。
    pub placed: Placed,
    /// 宿主空间当前物理步的随体参考系样本（含外层重力、平动/转动/角加速度）。
    pub sample: FrameSample,
    /// 直格空间（如载具）的局部包围盒 `(min, max)`（含端点）；大环或无界空间填 `None`。
    pub bounds: Option<([i32; 3], [i32; 3])>,
    /// 直格空间判定越界离舱的外扩余量（格），默认 `1.5`。
    pub exit_margin: f64,
    /// 下落方块自身物理材质。
    pub block_material: MaterialDef,
    /// 支撑面默认材质（未提供 [`Self::physics`] 时生效）。
    pub surface_material: MaterialDef,
    /// 可选的冻结物理材质注册表，用于按方块名称解析冰面/石面等真实摩擦配对。
    pub physics: Option<&'a PhysicsRegistry>,
}

impl<'a> SpaceEnv<'a> {
    /// 以默认材质参数构造空间环境。
    #[must_use]
    pub const fn new(placed: Placed, sample: FrameSample) -> Self {
        Self {
            placed,
            sample,
            bounds: None,
            exit_margin: 1.5,
            block_material: DEFAULT_FALLING_MATERIAL,
            surface_material: DEFAULT_SURFACE_MATERIAL,
            physics: None,
        }
    }

    /// 附加直格空间的包围盒（超出后触发离舱交接）。
    #[must_use]
    pub const fn with_bounds(mut self, min: [i32; 3], max: [i32; 3]) -> Self {
        self.bounds = Some((min, max));
        self
    }

    /// 附加冻结物理材质表。
    #[must_use]
    pub const fn with_physics(mut self, physics: &'a PhysicsRegistry) -> Self {
        self.physics = Some(physics);
        self
    }
}

/// 下落体停稳并原子写回宿主空间的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettledBlock {
    /// 所属宿主空间。
    pub host: SpaceKey,
    /// 已结束的下落体编号。
    pub body_id: u64,
    /// 写回宿主空间的各个格子与方块。
    pub cells: Vec<(BlockPos, BlockId)>,
}

/// 下落体遇到非整格障碍（如火把、半砖）或不可建区域碎裂成的掉落物记录。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrokenBlock {
    /// 所属宿主空间。
    pub host: SpaceKey,
    /// 碎裂发生的局部位置（格中心）。
    pub at: [f64; 3],
    /// 对应局部格子坐标。
    pub cell: BlockPos,
    /// 碎裂的方块编号。
    pub block: BlockId,
}

/// 越出附着空间边界或宿主空间移除时，经 `leave_frame` 换算到外层世界的下落体。
#[derive(Clone, Debug, PartialEq)]
pub struct ExitedBody {
    /// 原宿主空间。
    pub host: SpaceKey,
    /// 原下落体编号。
    pub body_id: u64,
    /// 外层世界姿态（含位置、朝向与叠加过一次表面速度的线速度）。
    pub pose: Pose,
    /// 相对锚点的方块成员列表。
    pub cells: Vec<BodyCell>,
}

/// 单次推进或成批推进产生的事件汇总。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepOutcome {
    /// 本轮新脱离宿主空间生成的下落体编号。
    pub spawned: Vec<u64>,
    /// 本轮从宿主空间中移除并转为下落体的格子坐标。
    pub removed_cells: Vec<(SpaceKey, BlockPos)>,
    /// 本轮停稳写回宿主空间的落块记录。
    pub settled: Vec<SettledBlock>,
    /// 本轮碎裂成物品的方块记录。
    pub broken: Vec<BrokenBlock>,
    /// 本轮离开空间边界需交接给外层刚体（如 `Fleet::spawn_loose`）的下落体。
    pub exited: Vec<ExitedBody>,
}

impl StepOutcome {
    /// 将另一轮结果合并到本汇总中。
    pub(crate) fn extend(&mut self, other: Self) {
        self.spawned.extend(other.spawned);
        self.removed_cells.extend(other.removed_cells);
        self.settled.extend(other.settled);
        self.broken.extend(other.broken);
        self.exited.extend(other.exited);
    }

    /// 没有任何状态变化。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.spawned.is_empty()
            && self.removed_cells.is_empty()
            && self.settled.is_empty()
            && self.broken.is_empty()
            && self.exited.is_empty()
    }
}

/// 存档编解码错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodecError {
    /// 字节头或魔数不匹配。
    BadHeader,
    /// 不支持的存档版本号。
    UnsupportedVersion(u16),
    /// 字节提前截断或末尾有多余脏数据。
    Truncated,
    /// 浮点字段非有限或结构体字段非法。
    InvalidData(String),
    /// 方块表缺少对应方块编号或名称。
    UnknownBlock(String),
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadHeader => f.write_str("空间下落体存档头无效"),
            Self::UnsupportedVersion(v) => write!(f, "不支持的空间下落体存档版本 {v}"),
            Self::Truncated => f.write_str("空间下落体存档字节截断或长度不符"),
            Self::InvalidData(msg) => write!(f, "空间下落体存档数据非法：{msg}"),
            Self::UnknownBlock(name) => write!(f, "方块表缺少方块：{name}"),
        }
    }
}

impl std::error::Error for CodecError {}
