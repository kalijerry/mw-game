//! 蓝图和批量套配方排着的活儿。

use super::SETTLE_MS;
use mw_world::BlockPos;

/// 一格上还没做完的活儿。
#[derive(Clone, Debug)]
pub(crate) enum Job {
    /// 放下这种方块。
    Place { pos: BlockPos, block: String },
    /// 创造模式放下这种方块：攒成批交给服务端，够不够得着都行。发出后 `wait_ms` 内不重发。
    Paste {
        pos: BlockPos,
        block: String,
        wait_ms: u32,
    },
    /// 套上设置文字。`wait_ms` 倒数完才问。
    Setup {
        pos: BlockPos,
        lines: Vec<String>,
        wait_ms: u32,
        tries: u8,
    },
    /// 读设置记进蓝图第 `index` 格。
    Read { pos: BlockPos, index: u32 },
}

impl Job {
    pub(super) fn pos(&self) -> BlockPos {
        match self {
            Self::Place { pos, .. }
            | Self::Paste { pos, .. }
            | Self::Setup { pos, .. }
            | Self::Read { pos, .. } => *pos,
        }
    }
}

pub(super) fn setup(pos: BlockPos, lines: Vec<String>) -> Job {
    Job::Setup {
        pos,
        lines,
        wait_ms: SETTLE_MS,
        tries: 0,
    }
}
