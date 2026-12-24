//! 一局游戏的存档：卸载区块写回、定时落盘。开档（新建或读取世界）已移到宿主，这里不再装配。
//!
//! 只存玩家改过的区块和元数据（种子、出生点、保底点、玩家位置），其余区块读档后
//! 由种子重新生成。没有存档目录时整个模块不起作用，世界只存在于内存。

pub(crate) mod item_order;
mod respawn;
mod scope;

use crate::player_motion::PlayerMotionSave;
use crate::saving_meta::SaveNotice;
use crate::saving_packs::PackSnapshot;
use glam::DVec3;
use mw_migrate::SaveLock;
use mw_save::{ChunkStore, DirStore, SaveError, SavedSource};
use mw_world::{BlockPos, Chunk, ChunkPos};
use mw_worldgen::WorldGen;
use std::path::PathBuf;
use std::sync::Arc;
mod evict;
mod save_with_packs;

/// 自动存档间隔，秒。
const AUTOSAVE_SECONDS: f32 = 30.;

type Source = SavedSource<WorldGen, DirStore>;

pub struct Saving {
    source: Arc<Source>,
    since: f32,
    reported_problems: usize,
    pub(crate) pending: Vec<SaveNotice>,
    pub(crate) dir: PathBuf,
    retry_snapshot: bool,
    _lock: Option<SaveLock>,
    /// 非主维度的视图：读写都落在该维度的命名空间，`None` 是主维度。
    scope: Option<String>,
}

mod notices;
