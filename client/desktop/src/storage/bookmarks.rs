//! `recipe_bookmarks.json` 的原子读写、损坏隔离与旧版 `Settings.bookmarks` 单向无损迁移。
#![forbid(unsafe_code)]

use super::{directory, fallback, reason};
use mw_items::BookmarkStore;
use mw_ui::i18n::tr_args;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::Duration,
};

const FILE: &str = "recipe_bookmarks.json";

static UNSAVED: Mutex<Option<(PathBuf, String)>> = Mutex::new(None);
static MOVED_TOLD: AtomicBool = AtomicBool::new(false);

fn unsaved() -> std::sync::MutexGuard<'static, Option<(PathBuf, String)>> {
    UNSAVED.lock().unwrap_or_else(|e| e.into_inner())
}

/// 读取独立收藏文件；首次缺失且旧设置含 `bookmarks` 时执行一次性幂等迁移并落盘。
pub fn load_bookmarks(legacy_keys: &[String]) -> (BookmarkStore, Option<String>) {
    let Ok(dir) = directory() else {
        return (BookmarkStore::migrate_legacy_keys(legacy_keys), None);
    };
    if let Some((_, text)) = unsaved().as_ref().filter(|(d, _)| *d == dir).cloned() {
        if let Ok(store) = BookmarkStore::from_json(&text) {
            return (store, None);
        }
    }
    let fb = fallback();
    let (store, notice, failed_json) = load_from(&dir, fb.as_deref(), legacy_keys);
    if let Some(json) = failed_json {
        *unsaved() = Some((dir, json));
    }
    (store, notice)
}

/// 原子保存收藏仓库；首选目录不可写时回退到备用用户目录，两处均失败时保留内存副本。
pub fn save_bookmarks(store: &BookmarkStore) -> Result<Option<String>, String> {
    let dir = directory()?;
    let json = store.to_json();
    let moved = save_to(&dir, fallback().as_deref(), &json);
    let mut pending = unsaved();
    match moved {
        Ok(moved) => {
            *pending = None;
            Ok(moved.filter(|_| !MOVED_TOLD.swap(true, Ordering::Relaxed)))
        }
        Err(message) => {
            *pending = Some((dir, json));
            Err(message)
        }
    }
}

/// 面向指定目录加载与迁移收藏文件（供单测离线验证）。
pub(crate) fn load_from(
    dir: &Path,
    other: Option<&Path>,
    legacy_keys: &[String],
) -> (BookmarkStore, Option<String>, Option<String>) {
    if let Some((path, text)) = newest(&[Some(dir), other]) {
        return match BookmarkStore::from_json(&text) {
            Ok(store) => (store, None, None),
            Err(e) => {
                let _ = preserve_corrupt(&path);
                let msg = tr_args(
                    "desk.storage.bookmarks_unreadable",
                    &[("error", &e.to_string())],
                );
                (BookmarkStore::new(), Some(msg), None)
            }
        };
    }
    let migrated = BookmarkStore::migrate_legacy_keys(legacy_keys);
    if migrated.is_empty() {
        return (migrated, None, None);
    }
    let json = migrated.to_json();
    match save_to(dir, other, &json) {
        Ok(moved) => (migrated, moved, None),
        Err(err) => (migrated, Some(err), Some(json)),
    }
}

fn newest(dirs: &[Option<&Path>]) -> Option<(PathBuf, String)> {
    dirs.iter()
        .flatten()
        .filter_map(|dir| {
            let path = dir.join(FILE);
            let text = fs::read_to_string(&path).ok()?;
            let time = fs::metadata(&path).and_then(|m| m.modified()).ok();
            Some((time, path, text))
        })
        .reduce(|a, b| if b.0 > a.0 { b } else { a })
        .map(|(_, path, text)| (path, text))
}

fn preserve_corrupt(src: &Path) -> io::Result<PathBuf> {
    let dir = src.parent().unwrap_or_else(|| Path::new("."));
    let first = dir.join(format!("{FILE}.corrupt"));
    let dst = if !first.exists() {
        first
    } else {
        (1u64..)
            .map(|n| dir.join(format!("{FILE}.{n}.corrupt")))
            .find(|p| !p.exists())
            .expect("unbounded corrupt backup index")
    };
    fs::rename(src, &dst)?;
    Ok(dst)
}

pub(crate) fn save_to(
    dir: &Path,
    other: Option<&Path>,
    json: &str,
) -> Result<Option<String>, String> {
    let Err(first) = write_atomic(dir, json) else {
        return Ok(None);
    };
    let path = dir.join(FILE).display().to_string();
    let why = reason(&first);
    match other {
        Some(other) if write_atomic(other, json).is_ok() => Ok(Some(tr_args(
            "desk.storage.bookmarks_saved_elsewhere",
            &[
                ("path", &path),
                ("reason", &why),
                ("fallback", &other.join(FILE).display().to_string()),
            ],
        ))),
        _ => Err(tr_args(
            "desk.storage.bookmarks_save_failed",
            &[("path", &path), ("reason", &why)],
        )),
    }
}

fn write_atomic(dir: &Path, json: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(format!("recipe_bookmarks-{}.tmp", std::process::id()));
    fs::write(&temp, json)?;
    let mut result = fs::rename(&temp, dir.join(FILE));
    for _ in 0..2 {
        if result.is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(30));
        result = fs::rename(&temp, dir.join(FILE));
    }
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests;
