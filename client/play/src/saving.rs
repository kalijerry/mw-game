//! 一局游戏的存档：新建或读取世界、卸载区块写回、定时落盘。
//!
//! 只存玩家改过的区块和元数据（种子、出生点、保底点、玩家位置），其余区块读档后
//! 由种子重新生成。没有存档目录时整个模块不起作用，世界只存在于内存。

pub(crate) mod item_order;
mod opened;
mod respawn;
mod scope;

pub use opened::Opened;

use crate::player_motion::{PlayerMotionSave, PLAYER_MOTION_KEY};
use crate::player_record::{self, PlayerRecordLoad};
use crate::saving_meta::{feet_on, generator_catalog, main_pin, parse_vec};
use crate::saving_meta::{validate_world_pin, SaveNotice};
use crate::saving_packs::{PackSnapshot, SavePath};
use glam::DVec3;
use mw_migrate::SaveLock;
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_runtime::{PackPlan, WorldWorkers};
use mw_save::{ChunkStore, DirStore, SaveError, SavedSource, WorldMeta};
use mw_world::{BlockPos, Chunk, ChunkPos, ChunkSource, Registry};
use mw_worldgen::versioning::{write_pin, GeneratorPin};
use mw_worldgen::{decode_overrides, encode_overrides, Palette, WorldGen};
use std::path::PathBuf;
use std::sync::Arc;
mod open_ops;
mod save_with_packs;
pub(super) use open_ops::open;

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
