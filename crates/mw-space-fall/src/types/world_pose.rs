//! 从 `types` 拆出：`world_pose`、`new`、`with_bounds` 等。

use super::*;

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

impl FallingBody {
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
