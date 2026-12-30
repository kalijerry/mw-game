//! 存档升级。
//!
//! 对已关闭且由调用方独占持有的存档执行恢复、探测与升级；交给存储使用前应先调用 [`recover`]。
#![forbid(unsafe_code)]
#![warn(missing_docs)]
mod codec;
mod dirfs;
mod journal;
pub mod layout;
mod memory;
pub mod open;
pub mod paged_convert;
mod paged_convert_io;
mod plan;
mod registry;
mod transaction;
pub mod upgrade;
pub use dirfs::DirFs;
pub use journal::recover;
pub use layout::{needs_layout_upgrade, upgrade_layout, LayoutReport};
pub use memory::MemFs;
pub use open::{open_or_upgrade, OpenError, OpenedSave, SaveLock, LOCK_FILE};
pub use paged_convert::{
    convert_whole_to_paged, export_paged_to_whole, PagedConvertReport, PagedConvertSpec, SplitPages,
};
pub use plan::probe;
pub use registry::*;
pub use transaction::migrate;
pub use upgrade::{needs_upgrade, upgrade_dir};

use mw_save::SaveError;
use std::collections::BTreeMap;
/// 面向迁移与恢复的文件系统抽象接口，路径均为相对存档根目录的 `/` 分隔路径。
pub trait SaveFs {
    /// 列出存档根目录下的全部相对文件路径。
    fn list(&self) -> Result<Vec<String>, SaveError>;
    /// 读取指定相对路径文件的全部字节。
    fn read(&self, name: &str) -> Result<Vec<u8>, SaveError>;
    /// 返回文件字节数；不存在返回 `None`。默认读取文件后取长度，目录实现可覆写为只查元数据。
    fn len(&self, name: &str) -> Result<Option<u64>, SaveError> {
        match self.read(name) {
            Ok(bytes) => Ok(Some(bytes.len() as u64)),
            Err(SaveError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
    /// 以原子替换方式将字节写入指定相对路径。
    fn write_atomic(&mut self, name: &str, bytes: &[u8]) -> Result<(), SaveError>;
    /// 将文件从 `from` 重命名为 `to`；目标已存在时返回错误。
    fn rename(&mut self, from: &str, to: &str) -> Result<(), SaveError>;
    /// 删除指定文件；文件不存在时视为成功。
    fn remove(&mut self, name: &str) -> Result<(), SaveError>;
}

/// 迁移与恢复过程中的错误类型。
#[derive(Debug)]
pub enum MigrateError {
    /// 底层存档读写或格式错误。
    Save(SaveError),
    /// 注册了相同作用域与起始版本的重复迁移步骤。
    Duplicate,
    /// 缺少从 `at` 继续升级所需的作用域迁移步骤。
    NoPath {
        /// 缺少迁移路径的作用域。
        scope: Scope,
        /// 断链处的起始版本号。
        at: u32,
    },
    /// 迁移输入输出格式非法、目标目录不合法或回读校验不一致。
    BadOutput,
    /// 迁移日志格式无效、内容不完整或回读不一致。
    InvalidJournal,
    /// 迁移备份缺失、损坏或回读不一致。
    InvalidBackup,
}
impl From<SaveError> for MigrateError {
    fn from(e: SaveError) -> Self {
        Self::Save(e)
    }
}

/// 各作用域的目标格式版本号配置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Targets {
    /// `world.txt` 元数据的目标格式版本。
    pub meta: u32,
    /// 地形区域文件的目标格式版本。
    pub region: u32,
    /// 各状态域的目标格式版本表，键为域名。
    pub states: BTreeMap<String, u32>,
}
/// 返回当前程序默认的目标格式版本配置。
pub fn current_targets() -> Targets {
    Targets {
        meta: mw_save::FORMAT_VERSION,
        region: 1,
        // `machines` / `power-blocks` 首四字节是条目数量，`fluid-fields` 井口存档首八字节是 `now_ms`，
        // 均不含单字节版本号；校验和仍由探测阶段统一检查，需要按域迁移时由宿主显式填入 `states`。
        states: BTreeMap::new(),
    }
}
/// 探测到的存档文件类别。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileKind {
    /// 世界元数据文件 `world.txt`。
    Meta,
    /// 地形区域文件 `r.<x>.<y>.<z>.mwr`。
    Region,
    /// 状态域文件，内部值为去掉 `_alt` 后缀后的域名。
    State(String),
    /// 迁移备份目录 `backup.v*` 下的文件。
    Backup,
    /// 已隔离的损坏文件。
    Quarantined,
    /// 迁移日志文件 `migrate.journal`。
    Journal,
    /// 独占打开存档目录时创建的锁文件 `.mw-lock`。
    Lock,
    /// 未识别的其他文件。
    Unknown,
}
/// 单个存档文件的只读探测结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileProbe {
    /// 相对存档根目录的文件名。
    pub name: String,
    /// 识别出的文件类别。
    pub kind: FileKind,
    /// 可解析出的格式版本号。
    pub version: Option<u32>,
    /// 格式解码与校验和是否通过（非受检类别固定为 `true`）。
    pub checksum_ok: bool,
}
/// 整个存档目录的只读探测结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    /// 目录下全部文件的探测条目。
    pub files: Vec<FileProbe>,
}

/// 迁移遇到可隔离损坏文件时的处理策略。
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorruptPolicy {
    /// 将损坏文件改名隔离后继续迁移其余文件。
    #[default]
    Quarantine,
    /// 直接中止迁移并保持原文件不变。
    Abort,
}
/// 执行一次迁移事务的可选参数。
#[derive(Debug, Clone)]
pub struct Options {
    /// 备份目录名与隔离文件名使用的时间戳或序号标识。
    pub stamp: u64,
    /// 迁移成功后保留的备份目录数量上限（`0` 表示不保留当前备份）。
    pub keep_backups: usize,
    /// 遇到可隔离损坏文件（非元数据）时的处理策略。
    pub corrupt: CorruptPolicy,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            stamp: 0,
            keep_backups: 3,
            corrupt: CorruptPolicy::Quarantine,
        }
    }
}
/// 迁移事务的最终结果状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// 无需恢复或升级，未改动存档文件。
    NoOp,
    /// 已完成迁移（及必要的损坏文件隔离）。
    Migrated,
    /// 已恢复中断升级，或迁移失败并尝试回滚，内部为原因说明。
    RolledBack(String),
    /// 因版本过新、缺少迁移路径或元数据损坏而拒绝迁移。
    Refused(Refusal),
}
/// 拒绝升级或打开存档的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// 文件格式版本高于当前程序支持的版本。
    TooNew {
        /// 版本过新的文件名。
        name: String,
        /// 实际读取到的版本号。
        found: u32,
        /// 当前支持的目标版本号。
        supported: u32,
    },
    /// 缺少从当前版本升至目标版本所需的迁移路径。
    NoPath {
        /// 缺少迁移路径的作用域。
        scope: Scope,
        /// 断链处的起始版本号。
        at: u32,
    },
    /// 元数据缺失、无法解析或校验失败，内部为原因说明。
    MetaCorrupt(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooNew {
                name,
                found,
                supported,
            } => write!(
                f,
                "{name} 的版本是 {found}，比本程序支持的 {supported} 新，请换新版本打开"
            ),
            Self::NoPath { scope, at } => write!(
                f,
                "存档是旧版本（{scope:?} {at}），本程序不再支持，请新建世界"
            ),
            Self::MetaCorrupt(why) => write!(f, "存档信息损坏：{why}"),
        }
    }
}

/// 迁移事务的执行报告。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// 本次迁移的最终结果状态。
    pub outcome: Outcome,
    /// 本次创建的备份目录名；未创建或已按策略删除时为 `None`。
    pub backup: Option<String>,
    /// 已迁移并写回的文件名列表。
    pub migrated: Vec<String>,
    /// 已改名隔离的损坏目标文件名列表。
    pub quarantined: Vec<String>,
    /// 实际执行的单步迁移总数。
    pub steps_applied: usize,
    /// A retained journal must be recovered before the save can be opened.
    pub recovery_required: bool,
    /// Deleting an obsolete backup is separate from the committed transaction.
    pub cleanup_warning: Option<String>,
}
impl Report {
    fn new(outcome: Outcome) -> Self {
        Self {
            outcome,
            backup: None,
            migrated: vec![],
            quarantined: vec![],
            steps_applied: 0,
            recovery_required: false,
            cleanup_warning: None,
        }
    }
}
