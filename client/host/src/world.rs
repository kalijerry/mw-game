//! 哪些世界归本地宿主。旧单机和它各存一份玩家数据，同一个世界不能轮流用两边打开，
//! 所以在世界元数据里记一笔，记过的只由本地宿主打开。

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
