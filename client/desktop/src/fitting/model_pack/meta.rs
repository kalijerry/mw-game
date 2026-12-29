//! 玩家模型包元数据、文件列表与安全限额校验辅助。

use super::zip::{EntryReject, ZipError};
use super::{MAX_ARCHIVE_BYTES, MAX_BBMODEL_BYTES, MAX_ENTRIES, MAX_META_BYTES, MAX_PNG_BYTES};
use mw_scene::voxel::figure::{Style, TILE_NAMES};
use mw_ui::i18n::{tr, tr_args};
use serde_json::Value;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub(super) struct PackMeta {
    pub(super) name: String,
    pub(super) author: String,
    pub(super) style: String,
    pub(super) replace: bool,
}

pub(super) fn entry_limit(name: &str) -> Result<usize, EntryReject> {
    if name == "meta.json" {
        return Ok(MAX_META_BYTES);
    }
    if !name.contains('/') && name.ends_with(".bbmodel") {
        return Ok(MAX_BBMODEL_BYTES);
    }
    if texture_slot(name).is_some() {
        return Ok(MAX_PNG_BYTES);
    }
    Err(EntryReject::Disallowed(name.to_owned()))
}

pub(super) fn texture_slot(name: &str) -> Option<&'static str> {
    let file = name.strip_prefix("textures/").unwrap_or(name);
    if file.contains('/') {
        return None;
    }
    let stem = file.strip_suffix(".png")?;
    TILE_NAMES.iter().copied().find(|&slot| slot == stem)
}

pub(super) fn map_zip_error(err: ZipError) -> String {
    match err {
        ZipError::BadZip(reason) => tr_args("desk.model_pack.bad_zip", &[("reason", &reason)]),
        ZipError::TooManyEntries => tr_args(
            "desk.model_pack.too_many_entries",
            &[("limit", &MAX_ENTRIES.to_string())],
        ),
        ZipError::Disallowed(name) => tr_args("desk.model_pack.forbidden_file", &[("name", &name)]),
        ZipError::Duplicate(name) => tr_args("desk.model_pack.duplicate_file", &[("name", &name)]),
        ZipError::ZipBomb => tr("desk.model_pack.zip_bomb"),
        ZipError::BadCrc(name) => tr_args("desk.model_pack.bad_crc", &[("name", &name)]),
        ZipError::TooLarge => tr_args(
            "desk.model_pack.too_large",
            &[("limit", &MAX_ARCHIVE_BYTES.to_string())],
        ),
    }
}

fn valid_text(value: &Value, max_chars: usize) -> Option<String> {
    let raw = value.as_str()?.trim();
    if raw.is_empty() || raw.chars().count() > max_chars || raw.chars().any(char::is_control) {
        return None;
    }
    Some(raw.to_owned())
}

pub(super) fn parse_meta(bytes: &[u8]) -> Result<PackMeta, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "not UTF-8".to_owned())?;
    let val: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let obj = val
        .as_object()
        .ok_or_else(|| "root must be an object".to_owned())?;
    for key in obj.keys() {
        if !matches!(
            key.as_str(),
            "format" | "name" | "author" | "style" | "replace"
        ) {
            return Err(format!("unknown field {key}"));
        }
    }
    if let Some(fmt) = obj.get("format") {
        if fmt.as_u64() != Some(1) {
            return Err("format must be 1".into());
        }
    }
    let name = obj
        .get("name")
        .and_then(|v| valid_text(v, 32))
        .ok_or_else(|| "name must be 1..=32 non-control chars".to_owned())?;
    let author = obj
        .get("author")
        .and_then(|v| valid_text(v, 48))
        .ok_or_else(|| "author must be 1..=48 non-control chars".to_owned())?;
    let style = match obj.get("style") {
        None => Style::default().key().to_owned(),
        Some(v) => {
            let s = v.as_str().unwrap_or("");
            if Style::ALL.into_iter().any(|it| it.key() == s) {
                s.to_owned()
            } else {
                return Err("style must be smith, ranger, or suit".into());
            }
        }
    };
    let replace = match obj.get("replace") {
        None => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("replace must be a boolean".into()),
    };
    Ok(PackMeta {
        name,
        author,
        style,
        replace,
    })
}

pub(super) fn zip_paths(dir: &Path) -> Result<Vec<PathBuf>, String> {
    if let Ok(meta) = fs::symlink_metadata(dir) {
        if !meta.is_dir() {
            return Err(tr("desk.model_pack.not_file"));
        }
    }
    let entries = match fs::read_dir(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.to_string()),
        Ok(it) => it,
    };
    let mut paths = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
        {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

pub(super) fn read_archive_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err(tr("desk.model_pack.not_file"));
    }
    if meta.len() > MAX_ARCHIVE_BYTES as u64 {
        return Err(tr_args(
            "desk.model_pack.too_large",
            &[("limit", &MAX_ARCHIVE_BYTES.to_string())],
        ));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(MAX_ARCHIVE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_ARCHIVE_BYTES {
        return Err(tr_args(
            "desk.model_pack.too_large",
            &[("limit", &MAX_ARCHIVE_BYTES.to_string())],
        ));
    }
    Ok(bytes)
}
