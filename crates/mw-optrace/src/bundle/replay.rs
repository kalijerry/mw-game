//! 现场重放载荷（`MWREPLAY`）：起点世界切片、输入与命令流、预期结果与逐步比对。
//!
//! 编码后的载荷可嵌入既有 `.mwbundle` 的 `save_slice`（`TAG_SAVE_SLICE = 9`），
//! 不改变 `.mwbundle` v1 头部和结构，完全向后兼容。
//!
//! 范围说明：先做服务端命令重放（按游戏时间推进）；画面逐帧一致不在本单范围。

mod codec;
mod compare;
mod decode;

pub use codec::{encode, ReplayError, VERSION};
pub use compare::{compare_steps, format_report, ReplayComparison, StepMismatch, SCOPE_NOTE};
pub use decode::decode;

use super::{SnapshotBundle, MAX_ATTACHMENT_BYTES};
use crate::ServerOp;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// 单个世界切片允许的最大文件数。
pub const MAX_REPLAY_FILES: usize = 1024;
/// 单个切片文件最大字节数（16 MiB）。
pub const MAX_REPLAY_FILE_BYTES: usize = 16 * 1024 * 1024;
/// 全部切片文件总字节数上限（48 MiB，小于 `.mwbundle` 单附件 64 MiB 上限）。
pub const MAX_REPLAY_TOTAL_BYTES: usize = 48 * 1024 * 1024;
/// 切片相对路径最大字节数。
pub const MAX_REPLAY_PATH_LEN: usize = 256;
/// 最多允许的玩法包名数量。
pub const MAX_REPLAY_PACKS: usize = 32;
/// 单个玩法包名最大字节数。
pub const MAX_REPLAY_PACK_LEN: usize = 64;
/// 最多允许的授权区块坐标数量。
pub const MAX_REPLAY_CHUNKS: usize = 256;
/// 最多允许的重放步骤数。
pub const MAX_REPLAY_STEPS: usize = 4096;
/// 单条命令规范字节数上限（与服务端 `MAX_CMD_LEN` 对齐）。
pub const MAX_REPLAY_CMD_BYTES: usize = 4096;
/// 单步预期状态域最大数量。
pub const MAX_REPLAY_DOMAINS: usize = 64;
/// 单个状态域最大字节数（4 MiB）。
pub const MAX_REPLAY_DOMAIN_BYTES: usize = 4 * 1024 * 1024;
/// 单个状态域名最大字节数。
pub const MAX_REPLAY_DOMAIN_NAME: usize = 128;
/// 允许的最大模拟步长（毫秒）。
pub const MAX_TICK_MS: u32 = 60_000;

/// 起点世界切片中的一个文件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SliceFile {
    /// 安全的相对路径，仅用 `/` 分隔。
    pub path: String,
    /// 文件原始字节。
    pub bytes: Vec<u8>,
}

/// 某一步执行前重放的玩家位姿输入。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresenceStep {
    /// 脚底世界坐标（格）。
    pub feet: [f64; 3],
    /// 偏航角（弧度）。
    pub yaw: f32,
    /// 俯仰角（弧度）。
    pub pitch: f32,
}

/// 原记录中某一步的预期结果，供重放逐步比对。
#[derive(Clone, Debug, PartialEq)]
pub struct ExpectedStep {
    /// 服务端判定记录（复用 [`ServerOp`]）。
    pub server: ServerOp,
    /// 可选的该步完成后各系统状态域快照（键为存档域名，可直接交由 `mw-trace-model::states` 比对）。
    pub domains: BTreeMap<String, Vec<u8>>,
}

/// 按游戏时间排列的一条重放输入与命令步骤。
#[derive(Clone, Debug, PartialEq)]
pub struct ReplayStep {
    /// 目标游戏时间（毫秒）。要求单调不减。
    pub game_ms: u64,
    /// 线上操作号（必须大于 0）。
    pub op: u64,
    /// 规范编码后的权威命令载荷字节。
    pub cmd_bytes: Vec<u8>,
    /// 执行命令前可选的玩家位姿输入。
    pub presence: Option<PresenceStep>,
    /// 原记录中该步的预期服务端结果。
    pub expected: Option<ExpectedStep>,
}

/// 一份完整的服务端命令重放包。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReplayBundle {
    /// 服务端固定步长（毫秒），须在 `1..=MAX_TICK_MS` 内。
    pub tick_ms: u32,
    /// 触发重放操作的逻辑玩家编号（不含真实玩家名或票据）。
    pub player_id: u64,
    /// 出生点世界坐标（64 位整数格）。
    pub spawn: [i64; 3],
    /// 启用的内置玩法包标识（空表示按存档记录自动恢复）。
    pub packs: Vec<String>,
    /// 授权给重放玩家的区块坐标列表（64 位整数区块坐标）。
    pub chunks: Vec<[i64; 3]>,
    /// 起点世界切片文件列表。
    pub files: Vec<SliceFile>,
    /// 按游戏时间排列的输入与命令流。
    pub steps: Vec<ReplayStep>,
}

/// 把重放包写入 [`SnapshotBundle::save_slice`]，保持 `.mwbundle` v1 格式不变。
pub fn embed_into(bundle: &mut SnapshotBundle, replay: &ReplayBundle) -> Result<(), ReplayError> {
    let bytes = encode(replay)?;
    if bytes.len() > MAX_ATTACHMENT_BYTES {
        return Err(ReplayError::TooLarge);
    }
    bundle.save_slice = Some(bytes);
    Ok(())
}

/// 若 [`SnapshotBundle::save_slice`] 携带 `MWREPLAY` 载荷则解码返回，否则返回 `Ok(None)`。
pub fn extract_from(bundle: &SnapshotBundle) -> Result<Option<ReplayBundle>, ReplayError> {
    let Some(bytes) = &bundle.save_slice else {
        return Ok(None);
    };
    if bytes.len() < 8 || &bytes[..8] != codec::MAGIC {
        return Ok(None);
    }
    decode(bytes).map(Some)
}

/// 校验相对路径安全：禁止空路径、绝对路径、反斜杠、盘符、控制字符与 `.`/`..` 段。
pub fn validate_rel_path(path: &str) -> Result<(), ReplayError> {
    if path.is_empty() || path.len() > MAX_REPLAY_PATH_LEN {
        return Err(ReplayError::Corrupt("invalid slice path length"));
    }
    if path.starts_with('/') || path.ends_with('/') || path.contains(['\\', ':', '\0']) {
        return Err(ReplayError::Corrupt("unsafe slice path"));
    }
    if path.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return Err(ReplayError::Corrupt("control char in slice path"));
    }
    for seg in path.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(ReplayError::Corrupt("invalid slice path segment"));
        }
    }
    Ok(())
}

/// 从存档目录采集起点世界切片（跳过符号链接，按路径排序并检查大小上限）。
pub fn capture_slice(dir: &Path) -> Result<Vec<SliceFile>, ReplayError> {
    let mut files = Vec::new();
    let mut total = 0usize;
    let mut seen = BTreeSet::new();
    walk_dir(dir, dir, &mut files, &mut total, &mut seen)?;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

fn walk_dir(
    root: &Path,
    cur: &Path,
    out: &mut Vec<SliceFile>,
    total: &mut usize,
    seen: &mut BTreeSet<String>,
) -> Result<(), ReplayError> {
    let rd = fs::read_dir(cur).map_err(|_| ReplayError::Corrupt("cannot read slice dir"))?;
    let mut entries: Vec<PathBuf> = Vec::new();
    for entry in rd {
        let entry = entry.map_err(|_| ReplayError::Corrupt("cannot read slice entry"))?;
        entries.push(entry.path());
    }
    entries.sort();
    for path in entries {
        let meta =
            fs::symlink_metadata(&path).map_err(|_| ReplayError::Corrupt("cannot stat entry"))?;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            walk_dir(root, &path, out, total, seen)?;
            continue;
        }
        if !meta.is_file() {
            continue;
        }
        if out.len() >= MAX_REPLAY_FILES {
            return Err(ReplayError::TooLarge);
        }
        let rel = path
            .strip_prefix(root)
            .map_err(|_| ReplayError::Corrupt("slice prefix mismatch"))?;
        let rel_str = rel
            .components()
            .map(|c| c.as_os_str().to_str())
            .collect::<Option<Vec<_>>>()
            .ok_or(ReplayError::Corrupt("non-utf8 slice path"))?
            .join("/");
        validate_rel_path(&rel_str)?;
        if !seen.insert(rel_str.clone()) {
            return Err(ReplayError::Corrupt("duplicate slice path"));
        }
        let len = usize::try_from(meta.len()).map_err(|_| ReplayError::TooLarge)?;
        if len > MAX_REPLAY_FILE_BYTES {
            return Err(ReplayError::TooLarge);
        }
        *total = total.checked_add(len).ok_or(ReplayError::TooLarge)?;
        if *total > MAX_REPLAY_TOTAL_BYTES {
            return Err(ReplayError::TooLarge);
        }
        let bytes = fs::read(&path).map_err(|_| ReplayError::Corrupt("cannot read slice file"))?;
        if bytes.len() != len {
            return Err(ReplayError::Corrupt("slice file changed during read"));
        }
        out.push(SliceFile {
            path: rel_str,
            bytes,
        });
    }
    Ok(())
}

impl ReplayBundle {
    /// 把起点世界切片安全还原到空目录 `dir`，逐项复验相对路径防止越界写入。
    pub fn materialize_slice(&self, dir: &Path) -> Result<(), ReplayError> {
        fs::create_dir_all(dir).map_err(|_| ReplayError::Corrupt("cannot create slice dir"))?;
        let mut seen = BTreeSet::new();
        let mut total = 0usize;
        for file in &self.files {
            validate_rel_path(&file.path)?;
            if !seen.insert(file.path.as_str()) {
                return Err(ReplayError::Corrupt("duplicate slice path"));
            }
            if file.bytes.len() > MAX_REPLAY_FILE_BYTES {
                return Err(ReplayError::TooLarge);
            }
            total = total
                .checked_add(file.bytes.len())
                .ok_or(ReplayError::TooLarge)?;
            if total > MAX_REPLAY_TOTAL_BYTES {
                return Err(ReplayError::TooLarge);
            }
            let target = file
                .path
                .split('/')
                .fold(dir.to_path_buf(), |p, s| p.join(s));
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|_| ReplayError::Corrupt("cannot create slice subdir"))?;
            }
            fs::write(&target, &file.bytes)
                .map_err(|_| ReplayError::Corrupt("cannot write slice file"))?;
        }
        Ok(())
    }
}
