//! 任务书规则：章节文件格式、默认与自定义的叠加合并，以及团队进度账本。
//!
//! 底座和玩法包各交一层默认章节（[`Layer`]），世界目录里的自定义层放在最后，
//! [`Book::build`] 把它们合成一本书。[`Progress`] 记一个团队的进度，只认游戏事件和游戏时间。
//! 本包不认识宿主、玩法包和图形类型，物品、方块、生物和维度一律用键名。
//! 文件写法见 `docs/guides/quest-format.md`。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod audit;
mod book;
mod edit;
mod graph;
mod index;
mod layer;
mod model;
mod progress;
mod quality;
mod rewards;
mod table;
mod team;
mod wire;

pub use audit::{ChapterCount, Known};
pub use book::{Book, Problem};
pub use edit::{edit_book, Edit};
pub use layer::Layer;
pub use model::{Chapter, Keys, Quest, Reward, Stack, Task, Text};
pub use progress::{Event, Progress, QuestState};
pub use rewards::ClaimError;
pub use team::{Ledger, Outcome};
pub use wire::{Command, Snapshot};
