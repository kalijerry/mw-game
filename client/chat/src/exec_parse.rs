//! 客户端 `/execute` 逻辑链与批改指令（`/setblock`、`/fill`、`/clone`）解析接线。
//!
//! 仅将聊天文本转发给 `mw_cheats::exec_chain::parse_execute_chain` 并生成
//! `mw_cheats::bulk_cmd` 请求结构；不修改现有 [`crate::Command`] 枚举，也不引入新依赖。
//! 所有世界坐标固定为 64 位整数（与 `mw_cheats::bulk_cmd::BlockPos` 一致）。

use mw_cheats::bulk_cmd::{
    plan_clone, plan_fill, plan_setblock, BlockPos, BulkCmdError, CloneMode, ClonePlan, FillMode,
    FillPlan, SetblockMode, SetblockPlan,
};
use mw_cheats::exec_chain::{
    parse_execute_chain, parse_execute_chain_with_limit, ExecChain, ExecError,
};
use std::fmt;

/// 解析后的 `/setblock` 请求。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetblockRequest {
    /// 目标世界坐标 `[x, y, z]`。
    pub pos: BlockPos,
    /// 目标方块标识。
    pub block: String,
    /// 替换策略。
    pub mode: SetblockMode,
}

impl SetblockRequest {
    /// 交由 `mw_cheats::bulk_cmd::plan_setblock` 校验并生成执行计划。
    pub fn into_plan(self) -> Result<SetblockPlan, BulkCmdError> {
        plan_setblock(self.pos, &self.block, self.mode)
    }
}

/// 解析后的 `/fill` 请求。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FillRequest {
    /// 选区起始角 `[x1, y1, z1]`。
    pub from: BlockPos,
    /// 选区对角 `[x2, y2, z2]`。
    pub to: BlockPos,
    /// 目标方块标识。
    pub block: String,
    /// 填充模式。
    pub mode: FillMode,
}

impl FillRequest {
    /// 交由 `mw_cheats::bulk_cmd::plan_fill` 校验体积上限并生成执行计划。
    pub fn into_plan(self, limit: usize) -> Result<FillPlan, BulkCmdError> {
        plan_fill(self.from, self.to, &self.block, self.mode, limit)
    }
}

/// 解析后的 `/clone` 请求。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloneRequest {
    /// 源选区起始角 `[x1, y1, z1]`。
    pub src_a: BlockPos,
    /// 源选区对角 `[x2, y2, z2]`。
    pub src_b: BlockPos,
    /// 目标区域最小角 `[dx, dy, dz]`。
    pub dst_min: BlockPos,
    /// 拷贝模式。
    pub mode: CloneMode,
}

impl CloneRequest {
    /// 交由 `mw_cheats::bulk_cmd::plan_clone` 校验重叠与体积上限并生成执行计划。
    pub fn into_plan(self, limit: usize) -> Result<ClonePlan, BulkCmdError> {
        plan_clone(self.src_a, self.src_b, self.dst_min, self.mode, limit)
    }
}

/// 通过聊天框接线解析出的执行链或批改请求。
#[derive(Clone, Debug, PartialEq)]
pub enum ParsedExecCmd {
    /// `/execute ...` 逻辑链。
    Execute(ExecChain),
    /// `/setblock ...` 单格修改请求。
    Setblock(SetblockRequest),
    /// `/fill ...` 区域填充请求。
    Fill(FillRequest),
    /// `/clone ...` 区域克隆请求。
    Clone(CloneRequest),
}

/// 聊天指令接线解析错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatExecParseError {
    /// `/execute` 解析错误。
    Execute(ExecError),
    /// 批改指令模式或规划校验错误。
    Bulk(BulkCmdError),
    /// 参数个数不合法。
    InvalidArgCount {
        /// 指令名（不含斜杠）。
        command: &'static str,
        /// 期望参数说明。
        expected: &'static str,
        /// 实际收到的参数个数。
        got: usize,
    },
    /// 64 位坐标分量解析失败。
    InvalidCoord {
        /// 坐标标签（如 `x`、`x1`、`dx`）。
        axis: &'static str,
        /// 原始文本。
        raw: String,
    },
    /// 方块标识为空或仅含空白。
    InvalidBlockId(String),
}

impl fmt::Display for ChatExecParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Execute(err) => write!(f, "{err}"),
            Self::Bulk(err) => write!(f, "{err}"),
            Self::InvalidArgCount {
                command,
                expected,
                got,
            } => write!(f, "/{command} expects {expected}, got {got} args"),
            Self::InvalidCoord { axis, raw } => {
                write!(f, "invalid 64-bit coord '{raw}' for '{axis}'")
            }
            Self::InvalidBlockId(raw) => write!(f, "invalid block id '{raw}'"),
        }
    }
}

impl std::error::Error for ChatExecParseError {}

impl From<ExecError> for ChatExecParseError {
    fn from(err: ExecError) -> Self {
        Self::Execute(err)
    }
}

impl From<BulkCmdError> for ChatExecParseError {
    fn from(err: BulkCmdError) -> Self {
        Self::Bulk(err)
    }
}

/// 转发 `/execute ...` 文本给 `mw_cheats::exec_chain::parse_execute_chain`。
pub fn parse_execute(input: &str) -> Result<ExecChain, ChatExecParseError> {
    Ok(parse_execute_chain(input)?)
}

/// 使用指定子句上限转发 `/execute ...` 文本给 `mw_cheats::exec_chain::parse_execute_chain_with_limit`。
pub fn parse_execute_with_limit(
    input: &str,
    max_clauses: usize,
) -> Result<ExecChain, ChatExecParseError> {
    Ok(parse_execute_chain_with_limit(input, max_clauses)?)
}

/// 解析 `/setblock <x> <y> <z> <block> [replace|keep|destroy]` 参数列表。
pub fn parse_setblock(args: &[&str]) -> Result<SetblockRequest, ChatExecParseError> {
    let (x, y, z, raw_block, raw_mode) = match args {
        [x, y, z, block] => (*x, *y, *z, *block, None),
        [x, y, z, block, mode] => (*x, *y, *z, *block, Some(*mode)),
        _ => {
            return Err(ChatExecParseError::InvalidArgCount {
                command: "setblock",
                expected: "4 or 5",
                got: args.len(),
            });
        }
    };
    let pos = parse_pos([x, y, z], ["x", "y", "z"])?;
    let block = parse_block_id(raw_block)?;
    let mode = match raw_mode {
        Some(word) => SetblockMode::parse_word(word)?,
        None => SetblockMode::default(),
    };
    Ok(SetblockRequest { pos, block, mode })
}

/// 解析 `/fill <x1> <y1> <z1> <x2> <y2> <z2> <block> [replace|keep|hollow|outline|destroy]` 参数列表。
pub fn parse_fill(args: &[&str]) -> Result<FillRequest, ChatExecParseError> {
    let (a, b, raw_block, raw_mode) = match args {
        [x1, y1, z1, x2, y2, z2, block] => ([*x1, *y1, *z1], [*x2, *y2, *z2], *block, None),
        [x1, y1, z1, x2, y2, z2, block, mode] => {
            ([*x1, *y1, *z1], [*x2, *y2, *z2], *block, Some(*mode))
        }
        _ => {
            return Err(ChatExecParseError::InvalidArgCount {
                command: "fill",
                expected: "7 or 8",
                got: args.len(),
            });
        }
    };
    let from = parse_pos(a, ["x1", "y1", "z1"])?;
    let to = parse_pos(b, ["x2", "y2", "z2"])?;
    let block = parse_block_id(raw_block)?;
    let mode = match raw_mode {
        Some(word) => FillMode::parse_word(word)?,
        None => FillMode::default(),
    };
    Ok(FillRequest {
        from,
        to,
        block,
        mode,
    })
}

/// 解析 `/clone <x1> <y1> <z1> <x2> <y2> <z2> <dx> <dy> <dz> [replace|masked|force]` 参数列表。
pub fn parse_clone(args: &[&str]) -> Result<CloneRequest, ChatExecParseError> {
    let (a, b, d, raw_mode) = match args {
        [x1, y1, z1, x2, y2, z2, dx, dy, dz] => {
            ([*x1, *y1, *z1], [*x2, *y2, *z2], [*dx, *dy, *dz], None)
        }
        [x1, y1, z1, x2, y2, z2, dx, dy, dz, mode] => (
            [*x1, *y1, *z1],
            [*x2, *y2, *z2],
            [*dx, *dy, *dz],
            Some(*mode),
        ),
        _ => {
            return Err(ChatExecParseError::InvalidArgCount {
                command: "clone",
                expected: "9 or 10",
                got: args.len(),
            });
        }
    };
    let src_a = parse_pos(a, ["x1", "y1", "z1"])?;
    let src_b = parse_pos(b, ["x2", "y2", "z2"])?;
    let dst_min = parse_pos(d, ["dx", "dy", "dz"])?;
    let mode = match raw_mode {
        Some(word) => CloneMode::parse_word(word)?,
        None => CloneMode::default(),
    };
    Ok(CloneRequest {
        src_a,
        src_b,
        dst_min,
        mode,
    })
}

/// 尝试将一整行聊天输入按 `/execute`、`/setblock`、`/fill`、`/clone` 解析。
///
/// 若首词不属于上述命令，返回 `Ok(None)`，交由现有 [`crate::parse`] 处理。
pub fn parse_chat_exec(input: &str) -> Result<Option<ParsedExecCmd>, ChatExecParseError> {
    let trimmed = input.trim();
    let mut parts = trimmed.split_whitespace();
    let Some(head) = parts.next() else {
        return Ok(None);
    };
    match head {
        "/execute" | "execute" => Ok(Some(ParsedExecCmd::Execute(parse_execute(trimmed)?))),
        "/setblock" | "setblock" => {
            let args: Vec<&str> = parts.collect();
            Ok(Some(ParsedExecCmd::Setblock(parse_setblock(&args)?)))
        }
        "/fill" | "fill" => {
            let args: Vec<&str> = parts.collect();
            Ok(Some(ParsedExecCmd::Fill(parse_fill(&args)?)))
        }
        "/clone" | "clone" => {
            let args: Vec<&str> = parts.collect();
            Ok(Some(ParsedExecCmd::Clone(parse_clone(&args)?)))
        }
        _ => Ok(None),
    }
}

fn parse_pos(raw: [&str; 3], axes: [&'static str; 3]) -> Result<BlockPos, ChatExecParseError> {
    Ok([
        parse_coord(raw[0], axes[0])?,
        parse_coord(raw[1], axes[1])?,
        parse_coord(raw[2], axes[2])?,
    ])
}

fn parse_coord(raw: &str, axis: &'static str) -> Result<i64, ChatExecParseError> {
    raw.parse::<i64>()
        .map_err(|_| ChatExecParseError::InvalidCoord {
            axis,
            raw: raw.to_owned(),
        })
}

fn parse_block_id(raw: &str) -> Result<String, ChatExecParseError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ChatExecParseError::InvalidBlockId(raw.to_owned()));
    }
    Ok(trimmed.to_owned())
}
