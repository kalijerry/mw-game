//! 卡关原因诊断与目标直跳算料请求的有界编解码。

use crate::{diagnose_quest, Book, JumpTarget, Progress, QuestDiagnostic, QuestState, Reward};
use mw_coord::Coord;
use serde::{Deserialize, Serialize};

/// 提示与直跳请求编解码的字节上限，防止畸形输入放大内存。
pub const MAX_HINT_BYTES: usize = 64 * 1024;
const HINT_MAGIC: &[u8; 4] = b"MWQH";
const JUMP_MAGIC: &[u8; 4] = b"MWCJ";
const WIRE_VERSION: u32 = 1;

/// 可序列化的任务阶段标识，对应 [`QuestState`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HintStage {
    /// 前置条件未满足，处于锁定状态。
    Locked,
    /// 前置已满足，正在进行中。
    Open,
    /// 本轮目标已达成。
    Done,
}

impl From<QuestState> for HintStage {
    fn from(state: QuestState) -> Self {
        match state {
            QuestState::Locked => Self::Locked,
            QuestState::Open => Self::Open,
            QuestState::Done => Self::Done,
        }
    }
}

/// 配方树或算料规划器直跳目标的类别。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CalcTargetKind {
    /// 物品键名。
    Item {
        /// 目标键名。
        key: String,
    },
    /// 流体键名。
    Fluid {
        /// 目标键名。
        key: String,
    },
    /// 方块键名。
    Block {
        /// 目标键名。
        key: String,
    },
    /// 生物键名。
    Mob {
        /// 目标键名。
        key: String,
    },
    /// 维度与可选 64 位水平目标坐标。
    Dimension {
        /// 维度键名。
        dimension: String,
        /// 目标水平坐标 `[x, z]`。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<[Coord; 2]>,
        /// 判定半径（格）。
        radius: u32,
    },
    /// 其他信号键名。
    Signal {
        /// 信号键名。
        key: String,
    },
}

impl From<&JumpTarget> for CalcTargetKind {
    fn from(target: &JumpTarget) -> Self {
        match target {
            JumpTarget::Item(key) => Self::Item { key: key.clone() },
            JumpTarget::Fluid(key) => Self::Fluid { key: key.clone() },
            JumpTarget::Block(key) => Self::Block { key: key.clone() },
            JumpTarget::Mob(key) => Self::Mob { key: key.clone() },
            JumpTarget::Dimension {
                dimension,
                at,
                radius,
            } => Self::Dimension {
                dimension: dimension.clone(),
                at: *at,
                radius: *radius,
            },
            JumpTarget::Signal(key) => Self::Signal { key: key.clone() },
        }
    }
}

/// 从任务目标直跳配方树或算料规划器的请求载荷。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalcJumpRequest {
    /// 来源任务标识。
    pub quest_id: String,
    /// 来源条件键名。
    pub task_key: String,
    /// 建议算料数量（通常取条件剩余缺口）。
    pub amount: u32,
    /// 为 `true` 时优先打开算料规划器，否则直跳配方树查表。
    pub prefer_calc: bool,
    /// 跳转目标描述。
    pub target: CalcTargetKind,
}

impl CalcJumpRequest {
    /// 由 [`JumpTarget`] 构建一条直跳请求。
    pub fn from_target(
        quest_id: impl Into<String>,
        task_key: impl Into<String>,
        amount: u32,
        target: &JumpTarget,
        prefer_calc: bool,
    ) -> Self {
        Self {
            quest_id: quest_id.into(),
            task_key: task_key.into(),
            amount,
            prefer_calc,
            target: CalcTargetKind::from(target),
        }
    }

    /// 编码为带魔数与版本的有界字节序列。
    pub fn encode_bytes(&self) -> Result<Vec<u8>, String> {
        encode_framed(JUMP_MAGIC, self, "直跳请求")
    }

    /// 解码并校验字节上限、魔数与版本。
    pub fn decode_bytes(bytes: &[u8]) -> Result<Self, String> {
        decode_framed(JUMP_MAGIC, bytes, "直跳请求")
    }
}

impl QuestDiagnostic {
    /// 将所有未达成条件的跳转目标转换为可序列化的直跳请求列表。
    pub fn jump_requests(&self, prefer_calc: bool) -> Vec<CalcJumpRequest> {
        let mut out = Vec::new();
        for gap in &self.incomplete_tasks {
            for target in &gap.targets {
                out.push(CalcJumpRequest::from_target(
                    self.quest_id.clone(),
                    gap.task_key.clone(),
                    gap.remaining,
                    target,
                    prefer_calc,
                ));
            }
        }
        out
    }
}

/// 单条结构化的任务卡关或状态原因。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum BlockerReason {
    /// 尚有前置任务未完成，导致当前任务被锁定。
    MissingRequires {
        /// 未完成的前置任务标识列表。
        ids: Vec<String>,
        /// 解锁还需再完成几个前置任务。
        needed: usize,
    },
    /// 某条完成条件尚未达成。
    IncompleteTask {
        /// 条件键名。
        task_key: String,
        /// 当前已完成数量。
        current: u32,
        /// 目标数量。
        target: u32,
        /// 剩余缺口。
        remaining: u32,
    },
    /// 本轮已完成且尚有奖励可领取。
    ReadyToClaim {
        /// 是否包含需手动选择的多选一奖励。
        has_choice: bool,
    },
    /// 本轮已完成且当前玩家已领取奖励。
    AlreadyClaimed,
}

/// 面向界面和跨进程传递的完整任务卡关提示包。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestHint {
    /// 任务标识。
    pub quest_id: String,
    /// 当前阶段。
    pub stage: HintStage,
    /// 是否被前置卡住。
    pub blocked: bool,
    /// 结构化原因列表。
    pub reasons: Vec<BlockerReason>,
    /// 关联的直跳配方/算料请求列表。
    pub jumps: Vec<CalcJumpRequest>,
}

impl QuestHint {
    /// 编码为带魔数与版本的有界字节序列。
    pub fn encode_bytes(&self) -> Result<Vec<u8>, String> {
        encode_framed(HINT_MAGIC, self, "任务提示")
    }

    /// 解码并校验字节上限、魔数与版本。
    pub fn decode_bytes(bytes: &[u8]) -> Result<Self, String> {
        decode_framed(HINT_MAGIC, bytes, "任务提示")
    }
}

/// 为指定任务与玩家构建结构化卡关提示包；任务不存在时返回 `None`。
pub fn build_quest_hint(
    book: &Book,
    progress: &Progress,
    quest_id: &str,
    player: u64,
    prefer_calc: bool,
) -> Option<QuestHint> {
    let quest = book.quest(quest_id)?;
    let diag = diagnose_quest(book, progress, quest_id)?;
    let mut reasons = Vec::new();
    if diag.is_blocked() && !diag.missing_requires.is_empty() {
        reasons.push(BlockerReason::MissingRequires {
            ids: diag.missing_requires.clone(),
            needed: diag.requires_needed,
        });
    }
    for gap in &diag.incomplete_tasks {
        reasons.push(BlockerReason::IncompleteTask {
            task_key: gap.task_key.clone(),
            current: gap.current,
            target: gap.target,
            remaining: gap.remaining,
        });
    }
    if diag.state == QuestState::Done {
        if progress.claimable(quest, player) {
            let has_choice = quest
                .rewards
                .iter()
                .any(|r| matches!(r, Reward::Choice { .. }));
            reasons.push(BlockerReason::ReadyToClaim { has_choice });
        } else {
            reasons.push(BlockerReason::AlreadyClaimed);
        }
    }
    Some(QuestHint {
        quest_id: diag.quest_id.clone(),
        stage: HintStage::from(diag.state),
        blocked: diag.is_blocked(),
        reasons,
        jumps: diag.jump_requests(prefer_calc),
    })
}

fn encode_framed<T: Serialize>(magic: &[u8; 4], value: &T, label: &str) -> Result<Vec<u8>, String> {
    let body = serde_json::to_vec(value).map_err(|e| format!("{label}序列化失败：{e}"))?;
    if body.len() + 8 > MAX_HINT_BYTES {
        return Err(format!("{label}编码字节超过上限"));
    }
    let mut out = Vec::with_capacity(body.len() + 8);
    out.extend_from_slice(magic);
    out.extend_from_slice(&WIRE_VERSION.to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

fn decode_framed<T: for<'de> Deserialize<'de>>(
    magic: &[u8; 4],
    bytes: &[u8],
    label: &str,
) -> Result<T, String> {
    if bytes.is_empty() || bytes.len() < 8 || bytes.len() > MAX_HINT_BYTES {
        return Err(format!("{label}字节长度越界"));
    }
    if &bytes[..4] != magic {
        return Err(format!("{label}魔数无效"));
    }
    let ver = u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| "版本头损坏")?);
    if ver != WIRE_VERSION {
        return Err(format!("{label}版本不受支持"));
    }
    serde_json::from_slice(&bytes[8..]).map_err(|e| format!("{label}解码失败：{e}"))
}
