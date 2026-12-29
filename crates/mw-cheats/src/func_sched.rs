//! `/function` 批量函数调度与 `/schedule` 游戏刻确定性延迟队列。
//!
//! 仅维护纯内存确定性状态（使用 `BTreeMap` 与单调序号保证同刻 FIFO 顺序），
//! 不依赖墙钟、文件 I/O、网络或自建线程。

mod schedule;

pub use schedule::{ScheduleMode, ScheduledTask, TickScheduler};

use std::collections::BTreeMap;
use std::fmt;

/// 默认最大函数调用栈深度。
pub const DEFAULT_FUNC_MAX_DEPTH: usize = 32;
/// 默认单次 `/function` 最大指令步数。
pub const DEFAULT_FUNC_MAX_STEPS: usize = 65_536;

/// 函数注册、调用或延迟调度错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FuncError {
    /// 函数标识为空或含空白字符。
    InvalidId(String),
    /// 函数已存在。
    DuplicateId(String),
    /// 未找到目标函数。
    NotFound(String),
    /// 调用栈深度超出限制。
    MaxDepthExceeded {
        /// 配置深度上限。
        limit: usize,
        /// 触发超限的目标函数。
        function: String,
    },
    /// 总指令步数超出预算。
    StepBudgetExceeded {
        /// 配置步数上限。
        limit: usize,
    },
    /// 宿主执行单行指令时报错。
    Host(String),
}

impl fmt::Display for FuncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId(id) => write!(f, "invalid function id: {id}"),
            Self::DuplicateId(id) => write!(f, "function already exists: {id}"),
            Self::NotFound(id) => write!(f, "unknown function: {id}"),
            Self::MaxDepthExceeded { limit, function } => {
                write!(
                    f,
                    "function depth exceeded (limit {limit}) calling {function}"
                )
            }
            Self::StepBudgetExceeded { limit } => {
                write!(f, "function step budget exceeded (limit {limit})")
            }
            Self::Host(msg) => write!(f, "function host error: {msg}"),
        }
    }
}

impl std::error::Error for FuncError {}

/// `/function` 执行预算。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FuncBudget {
    /// 允许的最大嵌套调用深度。
    pub max_depth: usize,
    /// 允许的最大执行行数（含嵌套调用指令本身）。
    pub max_steps: usize,
}

impl Default for FuncBudget {
    fn default() -> Self {
        Self {
            max_depth: DEFAULT_FUNC_MAX_DEPTH,
            max_steps: DEFAULT_FUNC_MAX_STEPS,
        }
    }
}

/// 一次 `/function` 执行后的统计摘要。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FuncReport {
    /// 累计执行的指令行数。
    pub steps_used: usize,
    /// 累计进入的函数调用次数（含根函数）。
    pub calls: usize,
    /// 到达的最大调用栈深度。
    pub max_depth_seen: usize,
}

/// 已清洗（去除空行与 `#` 注释行）的批量函数定义。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunctionDef {
    /// 函数标识。
    pub id: String,
    /// 待执行指令行列表。
    pub lines: Vec<String>,
}

impl FunctionDef {
    /// 解析多行文本：去除首尾空白、跳过空行及 `#` 开头注释行。
    pub fn from_source(id: &str, source: &str) -> Result<Self, FuncError> {
        validate_id(id)?;
        let lines = source
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(str::to_owned)
            .collect();
        Ok(Self {
            id: id.to_owned(),
            lines,
        })
    }
}

/// 确定性函数注册表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FunctionRegistry {
    functions: BTreeMap<String, FunctionDef>,
}

impl FunctionRegistry {
    /// 创建空注册表。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册新函数；重名或标识非法时报错。
    pub fn register(&mut self, id: &str, source: &str) -> Result<(), FuncError> {
        let def = FunctionDef::from_source(id, source)?;
        if self.functions.contains_key(id) {
            return Err(FuncError::DuplicateId(id.to_owned()));
        }
        self.functions.insert(id.to_owned(), def);
        Ok(())
    }

    /// 新增或覆盖同名函数定义。
    pub fn replace(&mut self, id: &str, source: &str) -> Result<(), FuncError> {
        let def = FunctionDef::from_source(id, source)?;
        self.functions.insert(id.to_owned(), def);
        Ok(())
    }

    /// 删除并返回指定函数。
    pub fn remove(&mut self, id: &str) -> Option<FunctionDef> {
        self.functions.remove(id)
    }

    /// 查询函数定义。
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&FunctionDef> {
        self.functions.get(id)
    }

    /// 按字典序遍历所有已注册函数标识。
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.functions.keys().map(String::as_str)
    }

    /// 以给定预算执行指定函数；遇到 `function <id>` 或 `/function <id>` 行自动受控递归。
    pub fn run(
        &self,
        id: &str,
        budget: FuncBudget,
        on_command: &mut impl FnMut(&str) -> Result<(), FuncError>,
    ) -> Result<FuncReport, FuncError> {
        let mut report = FuncReport::default();
        self.run_inner(id, 1, budget, &mut report, on_command)?;
        Ok(report)
    }

    fn run_inner(
        &self,
        id: &str,
        depth: usize,
        budget: FuncBudget,
        report: &mut FuncReport,
        on_command: &mut impl FnMut(&str) -> Result<(), FuncError>,
    ) -> Result<(), FuncError> {
        if depth > budget.max_depth {
            return Err(FuncError::MaxDepthExceeded {
                limit: budget.max_depth,
                function: id.to_owned(),
            });
        }
        let def = self
            .functions
            .get(id)
            .ok_or_else(|| FuncError::NotFound(id.to_owned()))?;
        report.calls = report.calls.saturating_add(1);
        report.max_depth_seen = report.max_depth_seen.max(depth);

        for line in &def.lines {
            report.steps_used = report.steps_used.saturating_add(1);
            if report.steps_used > budget.max_steps {
                return Err(FuncError::StepBudgetExceeded {
                    limit: budget.max_steps,
                });
            }
            if let Some(callee) = parse_function_call(line) {
                self.run_inner(callee, depth + 1, budget, report, on_command)?;
            } else {
                on_command(line)?;
            }
        }
        Ok(())
    }
}

pub(crate) fn validate_id(id: &str) -> Result<(), FuncError> {
    if id.is_empty() || id.chars().any(char::is_whitespace) {
        return Err(FuncError::InvalidId(id.to_owned()));
    }
    Ok(())
}

fn parse_function_call(line: &str) -> Option<&str> {
    let trimmed = line.strip_prefix('/').unwrap_or(line);
    let rest = trimmed.strip_prefix("function")?;
    let first = rest.chars().next()?;
    if !first.is_whitespace() {
        return None;
    }
    let arg = rest.trim();
    if arg.is_empty() {
        return None;
    }
    Some(arg.split_whitespace().next().unwrap_or(arg))
}
