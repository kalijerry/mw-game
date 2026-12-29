//! 宿主和界面之间的约定：界面读 [`Snapshot`]，发 [`Command`]。编码用 serde，传输归宿主。
//!
//! 界面拿到书后用 [`Book::build`] 重建，再用 [`Progress`] 的 `state`、`count`、`rounds`、
//! `claimable` 查每个任务；追踪哪几条、节点图缩放到哪是界面自己的事，不经服务端。

use crate::{AdvProgress, Book, Edit, Layer, PlayerStats, Progress};
use serde::{Deserialize, Serialize};

/// 玩家在任务书里的操作。服务端校验后执行，结果体现在下一份 [`Snapshot`] 里。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Command {
    /// 领取一个任务的奖励。
    Claim {
        /// 任务标识。
        quest: String,
        /// 按顺序给每个多选一奖励指定序号。
        picks: Vec<usize>,
    },
    /// 领取全部可领的奖励；带多选一的跳过。
    ClaimAll,
    /// 交付任务要收走的物品，背包里有多少交多少。
    Submit {
        /// 任务标识。
        quest: String,
    },
    /// 勾选确认项。
    Check {
        /// 任务标识。
        quest: String,
    },
    /// 改任务书本身；只有房主和管理员能做。
    Edit {
        /// 改什么。
        edit: Edit,
    },
}

/// 服务端发给一名玩家的任务书状态。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    /// 书的版本；默认层或自定义层变了就加一。
    pub revision: u64,
    /// 收件玩家，查可领奖励用。
    pub player: u64,
    /// 合并好的整本书；界面手里的版本没过时时为空。
    pub book: Option<Layer>,
    /// 玩家所在团队的进度。
    pub progress: Progress,
    /// 这名玩家能不能编辑任务书。
    #[serde(default)]
    pub can_edit: bool,
    /// 当前玩家的进度里程碑账本（旧服务端未携带时为空）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advancements: Option<AdvProgress>,
    /// 当前玩家的行为统计账本（旧服务端未携带时为空）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<PlayerStats>,
}

impl Book {
    /// 把合并结果压回一层，发给界面或整套导出。
    pub fn to_layer(&self) -> Layer {
        Layer {
            chapters: self.chapters().to_vec(),
            quests: self.quests().cloned().collect(),
            ..Layer::default()
        }
    }
}
