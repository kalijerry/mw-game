//! 每个个人方案是一层只有一个条目的本机衣橱。文件名由程序生成，显示名不参与路径。
use super::Catalog;
use mw_scene::voxel::figure::{
    wardrobe::{valid_id, MAX_WARDROBE_BYTES},
    FigureBook,
};
use mw_ui::i18n::tr;
use serde_json::{json, Value};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const LIMIT: usize = 128;

pub(super) fn encode(id: &str, model: &Value) -> String {
    json!({"format":1, "unit":40, "models":{(id):model}}).to_string()
}

fn files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    if fs::symlink_metadata(dir).is_ok_and(|m| !m.is_dir()) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let entries = match fs::read_dir(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(paths),
        other => other?,
    };
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_some_and(|s| s == "json") {
            paths.push(path);
            if paths.len() > LIMIT {
                break;
            }
        }
    }
    paths.sort();
    Ok(paths)
}

fn read_one(path: &Path, book: &mut FigureBook) -> Result<(String, Value), String> {
    let id = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    if !valid_id(id) || !id.starts_with("local_") || book.outfit(id).is_some() {
        return Err(tr("desk.fitting.conflict"));
    }
    let read = || -> io::Result<String> {
        if !fs::symlink_metadata(path)?.is_file() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut text = String::new();
        fs::File::open(path)?
            .take(MAX_WARDROBE_BYTES as u64 + 1)
            .read_to_string(&mut text)?;
        Ok(text)
    };
    let text = read().map_err(|e| e.to_string())?;
    if text.len() > MAX_WARDROBE_BYTES {
        return Err(tr("desk.fitting.too_large"));
    }
    let mut root: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if !root["models"]
        .as_object()
        .is_some_and(|m| m.len() == 1 && m.contains_key(id))
    {
        return Err(tr("desk.fitting.conflict"));
    }
    let errors = book.add_wardrobe(&text);
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    Ok((id.to_owned(), root["models"][id].take()))
}

/// 进世界和试衣间共用同一加载顺序。局内只保留通过检查的编译结果。
pub(super) fn load(
    root: &Path,
    book: &mut FigureBook,
    mut keep: impl FnMut(String, Value),
) -> Vec<String> {
    let mut warnings = Vec::new();
    let paths = match files(&root.join("outfits")) {
        Ok(paths) => paths,
        Err(e) => return vec![format!("{} · {e}", tr("desk.fitting.skipped"))],
    };
    if paths.len() > LIMIT {
        warnings.push(tr("desk.fitting.full"));
    }
    for path in paths.iter().take(LIMIT) {
        match read_one(path, book) {
            Ok((id, model)) => keep(id, model),
            Err(e) => warnings.push(format!(
                "{} · {} · {:.160}",
                tr("desk.fitting.skipped"),
                path.file_name().unwrap_or_default().to_string_lossy(),
                e
            )),
        }
    }
    warnings
}

impl Catalog {
    pub(super) fn save(&mut self, mut model: Value, name: &str) -> Result<String, String> {
        if name.trim().is_empty() || name.chars().count() > 32 || name.chars().any(char::is_control)
        {
            return Err(tr("desk.fitting.invalid_name"));
        }
        let name = name.trim();
        if mw_scene::voxel::figure::Style::ALL
            .into_iter()
            .any(|style| {
                let id = style.key();
                name.eq_ignore_ascii_case(id) || name == tr(&format!("desk.outfit.{id}"))
            })
            || self
                .book
                .outfits()
                .any(|(_, item)| item.name.trim().eq_ignore_ascii_case(name))
        {
            return Err(tr("desk.fitting.duplicate"));
        }
        let dir = self
            .root
            .as_ref()
            .ok_or_else(|| tr("desk.storage.no_save_dir"))?
            .join("outfits");
        if files(&dir).map_err(|e| e.to_string())?.len() >= LIMIT {
            return Err(tr("desk.fitting.full"));
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let id = format!("local_{stamp:x}");
        if self.book.outfit(&id).is_some() {
            return Err(tr("desk.fitting.conflict"));
        }
        model["name"] = json!(name);
        let text = encode(&id, &model);
        let mut candidate = self.book.clone();
        let errors = candidate.add_wardrobe(&text);
        if !errors.is_empty() {
            return Err(errors.join("\n"));
        }
        let path = dir.join(format!("{id}.json"));
        let write = || -> io::Result<()> {
            fs::create_dir_all(dir)?;
            let mut file = fs::File::create_new(&path)?;
            let result = file
                .write_all(text.as_bytes())
                .and_then(|()| file.sync_all());
            drop(file);
            if result.is_err() {
                let _ = fs::remove_file(path);
            }
            result
        };
        write().map_err(|e| format!("{} · {e}", tr("desk.fitting.save_failed")))?;
        self.book = candidate;
        self.sources.insert(id.clone(), model);
        Ok(id)
    }
}
