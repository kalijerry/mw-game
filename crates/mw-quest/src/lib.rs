//! 任务书规则：章节文件格式、默认与自定义的叠加合并，以及团队进度账本。
//!
//! 底座和玩法包各交一层默认章节（[`Layer`]），世界目录里的自定义层放在最后，
//! [`Book::build`] 把它们合成一本书。[`Progress`] 记一个团队的进度，只认游戏事件和游戏时间。
//! 本包不认识宿主、玩法包和图形类型，物品、方块、生物和维度一律用键名。
//! 文件写法见 `docs/guides/quest-format.md`。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod advancements;
mod advancements_data;
mod advancements_progress;
mod audit;
mod book;
mod claim_plan;
mod claim_summary;
mod diagnose;
mod edit;
mod graph;
mod hint_codec;
mod index;
mod layer;
mod model;
mod progress;
mod quality;
mod rewards;
mod stats;
mod stats_codec;
mod submit_plan;
mod table;
mod team;
mod wire;

pub use advancements::{AdvFrame, AdvNode, AdvTab, AdvTree, AdvTrigger, MAX_ADV_KEY_LEN};
pub use advancements_data::default_advancements;
pub use advancements_progress::{AdvEvent, AdvProgress, MAX_ADV_BYTES, MAX_ADV_ENTRIES};
pub use audit::{ChapterCount, Known};
pub use book::{Book, Problem};
pub use claim_plan::{ClaimBatch, ClaimScope};
pub use claim_summary::ClaimSummary;
pub use diagnose::{diagnose_quest, task_targets, JumpTarget, QuestDiagnostic, TaskGap};
pub use edit::{edit_book, Edit};
pub use hint_codec::{
    build_quest_hint, BlockerReason, CalcJumpRequest, CalcTargetKind, HintStage, QuestHint,
    MAX_HINT_BYTES,
};
pub use layer::Layer;
pub use model::{Chapter, Keys, Quest, Reward, Stack, Task, Text};
pub use progress::{Event, Progress, QuestState};
pub use rewards::ClaimError;
pub use stats::{
    BlockStat, GeneralStats, MobStat, MoveKind, PlayerStats, MAX_STAT_KEYS, MAX_STAT_KEY_LEN,
};
pub use stats_codec::{format_distance_mm, format_duration_ms, MAX_STATS_BYTES};
pub use submit_plan::{SubmitPlan, SubmitPriority, SubmitShortfall};
pub use team::{Ledger, Outcome};
pub use wire::{Command, Snapshot};
