//! 玩家导入的自制人物模型包（`<存档目录>/player_models/*.zip`）。
//! 只读取并校验数据（`meta.json`、1 个 `.bbmodel`、人物槽位 PNG 贴图），零脚本执行。

mod bbmodel;
mod bbmodel_joint;
mod bbmodel_part;
mod meta;
mod zip;

#[cfg(test)]
mod test_fixtures;
#[cfg(test)]
mod tests;

use meta::{entry_limit, map_zip_error, parse_meta, read_archive_bytes, texture_slot, zip_paths};
use mw_graphics::voxel::{compose::Image, pack_load};
use mw_scene::voxel::figure::{wardrobe::valid_id, FigureBook, Style, TILE_NAMES};
use mw_ui::i18n::{tr, tr_args};
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;
use zip::Limits;

/// 玩家模型包目录名，位于用户存档根目录下。
pub const DIR_NAME: &str = "player_models";
/// 单个 `.zip` 压缩包字节上限（4 MiB）。
pub const MAX_ARCHIVE_BYTES: usize = 4 * 1024 * 1024;
/// 单个压缩包最多条目数。
pub const MAX_ENTRIES: usize = 64;
/// `meta.json` 解压后字节上限（16 KiB）。
pub const MAX_META_BYTES: usize = 16 * 1024;
/// `.bbmodel` 解压后字节上限（1 MiB）。
pub const MAX_BBMODEL_BYTES: usize = 1024 * 1024;
/// 单张 PNG 贴图解压后字节上限（512 KiB）。
pub const MAX_PNG_BYTES: usize = 512 * 1024;
/// 单张 PNG 贴图边长上限（像素）。
pub const MAX_PNG_SIDE: u32 = 256;
/// 单个压缩包全部条目解压总字节上限（8 MiB）。
pub const MAX_TOTAL_BYTES: usize = 8 * 1024 * 1024;
/// 最多加载的模型包数量。
pub const MAX_PACKS: usize = 64;

/// 已导入模型包的显示元数据与自定义贴图。
#[derive(Clone)]
pub(crate) struct PackInfo {
    pub(crate) author: String,
    pub(crate) tiles: HashMap<String, Image>,
}

fn load_one(path: &Path, book: &mut FigureBook) -> Result<(String, PackInfo), String> {
    let id = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    if !valid_id(id) || id.starts_with("local_") {
        return Err(tr("desk.model_pack.bad_id"));
    }
    if Style::ALL.into_iter().any(|s| s.key() == id) || book.outfit(id).is_some() {
        return Err(tr("desk.model_pack.conflict"));
    }
    let raw = read_archive_bytes(path)?;
    let limits = Limits {
        max_archive_bytes: MAX_ARCHIVE_BYTES,
        max_entries: MAX_ENTRIES,
        max_total_bytes: MAX_TOTAL_BYTES,
        max_entry_bytes: entry_limit,
    };
    let entries = zip::read_zip(&raw, &limits).map_err(map_zip_error)?;
    let meta_entry = entries
        .get("meta.json")
        .ok_or_else(|| tr("desk.model_pack.missing_meta"))?;
    let meta = parse_meta(&meta_entry.bytes)
        .map_err(|reason| tr_args("desk.model_pack.bad_meta", &[("reason", &reason)]))?;

    let models: Vec<(&String, &zip::ArchiveEntry)> = entries
        .iter()
        .filter(|(k, _)| !k.contains('/') && k.ends_with(".bbmodel"))
        .collect();
    if models.len() != 1 {
        return Err(tr_args(
            "desk.model_pack.bad_bbmodel_count",
            &[("count", &models.len().to_string())],
        ));
    }
    let (model_name, model_entry) = models[0];
    let model_text = std::str::from_utf8(&model_entry.bytes).map_err(|_| {
        tr_args(
            "desk.model_pack.bad_model",
            &[("name", model_name), ("reason", "not UTF-8")],
        )
    })?;

    let mut tiles = HashMap::new();
    for (name, entry) in &entries {
        let Some(slot) = texture_slot(name) else {
            continue;
        };
        if tiles.contains_key(slot) {
            return Err(tr_args("desk.model_pack.duplicate_file", &[("name", slot)]));
        }
        let img = pack_load::decode_png(&entry.bytes, MAX_PNG_SIDE).map_err(|reason| {
            tr_args(
                "desk.model_pack.bad_texture",
                &[("name", name), ("reason", &reason)],
            )
        })?;
        if img.width != img.height {
            return Err(tr_args(
                "desk.model_pack.bad_texture",
                &[("name", name), ("reason", "texture must be square")],
            ));
        }
        tiles.insert(slot.to_owned(), img);
    }
    if tiles.is_empty() {
        return Err(tr("desk.model_pack.missing_texture"));
    }

    let entry = bbmodel::to_wardrobe_entry(model_text, &meta.name, &meta.style, meta.replace)
        .map_err(|reason| {
            tr_args(
                "desk.model_pack.bad_model",
                &[("name", model_name), ("reason", &reason)],
            )
        })?;
    let wardrobe = json!({ "format": 1, "unit": 40, "models": { (id): entry } }).to_string();
    let errors = book.add_wardrobe(&wardrobe);
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    Ok((
        id.to_owned(),
        PackInfo {
            author: meta.author,
            tiles,
        },
    ))
}

/// 扫描 `<root>/player_models/*.zip`，把有效包写入 `book` 并返回提示信息。
pub(crate) fn load_dir(
    root: &Path,
    book: &mut FigureBook,
) -> (HashMap<String, PackInfo>, Vec<String>) {
    let dir = root.join(DIR_NAME);
    let mut infos = HashMap::new();
    let mut warnings = Vec::new();
    let paths = match zip_paths(&dir) {
        Ok(list) => list,
        Err(err) => {
            warnings.push(format!("{} · {err}", tr("desk.model_pack.skipped")));
            return (infos, warnings);
        }
    };
    if paths.len() > MAX_PACKS {
        warnings.push(tr_args(
            "desk.model_pack.full",
            &[("limit", &MAX_PACKS.to_string())],
        ));
    }
    for path in paths.into_iter().take(MAX_PACKS) {
        match load_one(&path, book) {
            Ok((id, info)) => {
                infos.insert(id, info);
            }
            Err(err) => {
                let file = path.file_name().unwrap_or_default().to_string_lossy();
                warnings.push(format!(
                    "{} · {file} · {err}",
                    tr("desk.model_pack.skipped")
                ));
            }
        }
    }
    (infos, warnings)
}

/// 按 `player_pack/<id>/<slot>` 列表按需从 `<root>/player_models/<id>.zip` 读取贴图。
pub(crate) fn load_images_for(root: &Path, named: &[(u16, String)]) -> HashMap<u16, Image> {
    let dir = root.join(DIR_NAME);
    let by_id: HashMap<String, std::path::PathBuf> = zip_paths(&dir)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| Some((p.file_stem()?.to_str()?.to_owned(), p)))
        .collect();
    let mut cache: HashMap<String, HashMap<String, Image>> = HashMap::new();
    let mut out = HashMap::new();
    for (slot, name) in named {
        let Some(rest) = name.strip_prefix("player_pack/") else {
            continue;
        };
        let Some((id, tex)) = rest.split_once('/') else {
            continue;
        };
        if !valid_id(id) || id.starts_with("local_") || !TILE_NAMES.contains(&tex) {
            continue;
        }
        let images = cache.entry(id.to_owned()).or_insert_with(|| {
            let Some(path) = by_id.get(id) else {
                return HashMap::new();
            };
            let mut dummy = FigureBook::default();
            load_one(path, &mut dummy)
                .map(|(_, info)| info.tiles)
                .unwrap_or_default()
        });
        if let Some(img) = images.get(tex) {
            out.insert(*slot, img.clone());
        }
    }
    out
}
