//! 哪些世界归本地宿主。旧单机和它各存一份玩家数据，同一个世界不能轮流用两边打开，
//! 所以在世界元数据里记一笔，记过的只由本地宿主打开。

use mw_migrate::SaveLock;
use std::path::{Path, PathBuf};

const RECORD: &str = "local_host";

/// 这个世界是否归本地宿主。读不出元数据时算不是。
pub fn is_hosted(dir: &Path) -> bool {
    mw_save::read_world_meta(dir).is_ok_and(|m| m.records.contains_key(RECORD))
}

/// 把一个刚建好的世界或存档副本交给本地宿主。世界必须没有打开。
pub fn mark_hosted(dir: &Path) -> Result<(), String> {
    mw_save::manage::set_record(dir, RECORD, "1").map_err(|e| e.to_string())
}

/// 把旧单机存档的副本整理好交给本地宿主：旧布局先升成代文件布局，再记上归属。
///
/// 只能用在副本上：升级会改写目录里的文件，也不另做备份，原存档就是备份。
/// 版本太新或内容损坏时报错，副本可能只改了一半，由调用方删掉。
pub fn adopt_copy(dir: &Path) -> Result<(), String> {
    let _lock = SaveLock::acquire(dir).map_err(|e| e.to_string())?;
    if mw_migrate::needs_layout_upgrade(dir).map_err(|e| format!("{e:?}"))? {
        let done = mw_save::generation::import_legacy(dir).map_err(|e| e.to_string())?;
        // 跳过的文件不会进新布局，进去玩会缺一块地形或一类状态。
        if !done.skipped.is_empty() {
            return Err(done.skipped.join("; "));
        }
    }
    mark_hosted(dir)
}

/// 副本记下的来源：种子加原目录名。只记目录名的话，删掉原世界再建同名的会认错。
const ORIGIN: &str = "local_host_from";

fn origin_key(origin: &Path) -> Option<String> {
    let seed = mw_save::read_world_meta(origin).ok()?.seed;
    Some(format!("{seed}:{}", origin.file_name()?.to_str()?))
}

/// 记下 `copy` 是从 `origin` 复制来的。两个世界都不能开着。
pub fn remember_origin(copy: &Path, origin: &Path) -> Result<(), String> {
    let key = origin_key(origin).ok_or("cannot read the original world")?;
    mw_save::manage::set_record(copy, ORIGIN, &key).map_err(|e| e.to_string())
}

/// `origin` 旁边由它复制出来、归本地宿主的世界；有多份时取最近写过的那份。
pub fn copy_of(origin: &Path) -> Option<PathBuf> {
    let key = origin_key(origin)?;
    let written = |dir: &Path| {
        let meta = std::fs::metadata(dir.join("world.txt")).or_else(|_| std::fs::metadata(dir));
        meta.and_then(|m| m.modified()).ok()
    };
    std::fs::read_dir(origin.parent()?)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|dir| {
            mw_save::read_world_meta(dir).is_ok_and(|m| {
                m.records.contains_key(RECORD) && m.records.get(ORIGIN) == Some(&key)
            })
        })
        .max_by_key(|dir| written(dir))
}
