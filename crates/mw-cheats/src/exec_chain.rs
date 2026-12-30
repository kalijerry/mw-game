//! `/execute` 逻辑链求值框架（纯内存确定性规则底座）。
//!
//! 仅描述上下文变换、条件分支、结果回写与受控步数/深度预算的求值契约，
//! 不依赖世界存储、指令解析器、网络或墙钟。世界坐标固定使用 64 位 [`Coord`]。

mod eval;
pub mod parse;

pub use eval::{ExecChain, ExecHost};
pub use parse::{parse_execute_chain, parse_execute_chain_with_limit};

use crate::RangeBound;
use mw_coord::Coord;
use std::fmt;

/// 默认最大求值步数预算。
pub const DEFAULT_EXEC_MAX_STEPS: usize = 65_536;
/// 默认最大分支递归深度。
pub const DEFAULT_EXEC_MAX_DEPTH: usize = 64;

/// `/execute` 求值预算限制。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExecBudget {
    /// 允许消耗的最大总步数。
    pub max_steps: usize,
    /// 允许的最大子句递归深度。
    pub max_depth: usize,
}

impl Default for ExecBudget {
    fn default() -> Self {
        Self {
            max_steps: DEFAULT_EXEC_MAX_STEPS,
            max_depth: DEFAULT_EXEC_MAX_DEPTH,
        }
    }
}

/// `/execute` 求值错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecError {
    /// 总步数超出预算。
    StepBudgetExceeded {
        /// 配置上限。
        limit: usize,
    },
    /// 递归深度超出预算。
    MaxDepthExceeded {
        /// 配置上限。
        limit: usize,
    },
    /// 子句参数非法（如坐标溢出或非有限角度）。
    InvalidClause(String),
    /// 宿主回调报错。
    Host(String),
}

impl fmt::Display for ExecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StepBudgetExceeded { limit } => {
                write!(f, "execute step budget exceeded (limit {limit})")
            }
            Self::MaxDepthExceeded { limit } => {
                write!(f, "execute recursion depth exceeded (limit {limit})")
            }
            Self::InvalidClause(msg) => write!(f, "invalid execute clause: {msg}"),
            Self::Host(msg) => write!(f, "execute host error: {msg}"),
        }
    }
}

impl std::error::Error for ExecError {}

/// `/execute` 当前执行上下文。
#[derive(Clone, Debug, PartialEq)]
pub struct ExecContext {
    /// 执行者标识（空字符串表示无实体/服务端来源）。
    pub executor: String,
    /// 64 位世界格子坐标 `[x, y, z]`。
    pub pos: [Coord; 3],
    /// 偏航角（度），`0` 朝 `+Z`，`90` 朝 `-X`。
    pub yaw_deg: f64,
    /// 俯仰角（度），正值向下俯视。
    pub pitch_deg: f64,
    /// 维度标识。
    pub dimension: String,
    /// 最近一步执行是否成功。
    pub is_success: bool,
    /// 最近一步执行的整数返回值。
    pub result_value: i64,
}

impl ExecContext {
    /// 构造默认朝向与初始结果状态的执行上下文。
    #[must_use]
    pub fn new(executor: impl Into<String>, pos: [Coord; 3], dimension: impl Into<String>) -> Self {
        Self {
            executor: executor.into(),
            pos,
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            dimension: dimension.into(),
            is_success: false,
            result_value: 0,
        }
    }

    /// 设置朝向角度（度）。
    #[must_use]
    pub fn with_rotation(mut self, yaw_deg: f64, pitch_deg: f64) -> Self {
        self.yaw_deg = yaw_deg;
        self.pitch_deg = pitch_deg;
        self
    }

    /// 将当前朝向转向目标 64 位世界坐标（使用 `i128` 差值避免大坐标溢出）。
    pub fn face_toward(&mut self, target: [Coord; 3]) {
        let dx = (i128::from(target[0]) - i128::from(self.pos[0])) as f64;
        let dy = (i128::from(target[1]) - i128::from(self.pos[1])) as f64;
        let dz = (i128::from(target[2]) - i128::from(self.pos[2])) as f64;
        let horiz = dx.hypot(dz);
        if horiz == 0.0 && dy == 0.0 {
            return;
        }
        self.yaw_deg = (-dx).atan2(dz).to_degrees();
        self.pitch_deg = (-dy).atan2(horiz).to_degrees();
    }
}

/// 由宿主解析出的实体引用快照。
#[derive(Clone, Debug, PartialEq)]
pub struct EntityRef {
    /// 实体标识。
    pub id: String,
    /// 64 位世界坐标 `[x, y, z]`。
    pub pos: [Coord; 3],
    /// 偏航角（度）。
    pub yaw_deg: f64,
    /// 俯仰角（度）。
    pub pitch_deg: f64,
    /// 所在维度标识。
    pub dimension: String,
}

/// `if` / `unless` 子句支持的条件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecCondition {
    /// 目标选择器或实体是否存在。
    Entity(String),
    /// 指定 64 位世界坐标的方块是否匹配。
    Block {
        /// 方块世界坐标 `[x, y, z]`。
        pos: [Coord; 3],
        /// 方块标识。
        block_id: String,
    },
    /// 计分板目标分数是否落在闭区间内。
    Score {
        /// 计分目标名。
        objective: String,
        /// 条目持有者名。
        holder: String,
        /// 允许的闭区间范围。
        range: RangeBound<i64>,
    },
    /// 扩展自定义条件键。
    Custom(String),
}

/// `store` 子句记录的内容类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreMode {
    /// 记录整数返回值 `result_value`。
    Result,
    /// 记录成功标志（`1` 或 `0`）。
    Success,
}

/// `store` 子句回写目标。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreTarget {
    /// 写入计分板条目。
    Score {
        /// 计分目标名。
        objective: String,
        /// 条目持有者名。
        holder: String,
    },
    /// 写入自定义目标键。
    Custom(String),
}

/// `/execute` 子句枚举。
#[derive(Clone, Debug, PartialEq)]
pub enum ExecClause {
    /// `as <target>`：切换执行者标识，保留原位置与朝向。
    As(String),
    /// `at <target>`：切换位置、朝向与维度，保留原执行者标识。
    At(String),
    /// `positioned <x y z>`：直接设定 64 位世界坐标。
    Positioned([Coord; 3]),
    /// `positioned ~dx ~dy ~dz`：在当前 64 位坐标上做 checked 偏移。
    PositionedOffset([Coord; 3]),
    /// `rotated <yaw> <pitch>`：设定朝向角度（度）。
    Rotated {
        /// 偏航角（度）。
        yaw_deg: f64,
        /// 俯仰角（度）。
        pitch_deg: f64,
    },
    /// `facing <x y z>`：朝向目标 64 位世界坐标。
    Facing([Coord; 3]),
    /// `in <dimension>`：切换维度标识。
    In(String),
    /// `if <condition>`：条件为真时继续。
    If(ExecCondition),
    /// `unless <condition>`：条件为假时继续。
    Unless(ExecCondition),
    /// `store <mode> <target>`：将后续子链结果写入目标。
    Store {
        /// 写入数值还是成功标志。
        mode: StoreMode,
        /// 回写目标。
        target: StoreTarget,
    },
    /// `run <command>`：执行末端指令。
    Run(String),
}

/// 末端指令或整条逻辑链的执行结果摘要。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExecOutcome {
    /// 是否至少有一次成功执行或条件通过。
    pub success: bool,
    /// 累计或末端返回值。
    pub value: i64,
    /// 实际调用 `run_command` 的次数。
    pub invocations: usize,
    /// 累计消耗步数。
    pub steps_used: usize,
    /// 执行期间到达的最大深度。
    pub max_depth_seen: usize,
}
