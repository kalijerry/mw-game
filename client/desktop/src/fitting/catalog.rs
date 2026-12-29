//! 先在后台构造候选目录。只保留三套人体贴图，退出试衣间就释放。
use crate::voxel_pack;
use mw_graphics::voxel::{compose::Image, pack_load};
use mw_scene::voxel::figure::{FigureBook, Style, TILE_NAMES};
use mw_scene::voxel::resource::parse_manifest;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) struct Catalog {
    pub book: FigureBook,
    pub root: Option<PathBuf>,
    pub warnings: Vec<String>,
    pub sources: HashMap<String, Value>,
    pub packs: HashMap<String, super::model_pack::PackInfo>,
    pub tiles: HashMap<&'static str, Vec<Option<Image>>>,
}

impl Catalog {
    pub fn tiles_for(&self, id: &str, style: Style) -> Vec<Option<Image>> {
        let mut base = self.tiles[style.key()].clone();
        if let Some(pack) = self.packs.get(id) {
            for (slot, img) in base.iter_mut().zip(TILE_NAMES) {
                if let Some(custom) = pack.tiles.get(img) {
                    *slot = Some(custom.clone());
                }
            }
        }
        base
    }

    pub fn read(layers: &[PathBuf], root: Option<PathBuf>) -> Result<Self, String> {
        let base = layers.first().ok_or("找不到材质包目录")?;
        let mut book = FigureBook::default();
        let mut sources = HashMap::new();
        let mut problems = Vec::new();
        if let Some(text) = optional(&base.join("models/players.json"))? {
            let (models, errors) = FigureBook::parse(&text);
            problems.extend(
                errors
                    .into_iter()
                    .map(|e| format!("models/players.json · {e}")),
            );
            book = models;
        }
        for dir in layers {
            let manifest = dir.join("pack.json");
            let json = std::fs::read_to_string(&manifest)
                .map_err(|e| format!("{} · {e}", manifest.display()))?;
            parse_manifest(&json).map_err(|e| format!("{} · {e}", dir.display()))?;
            if let Some(text) = voxel_pack::load_wardrobe(dir, &mut book, &mut problems) {
                let mut root: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                if let Value::Object(models) = root["models"].take() {
                    sources.extend(models);
                }
            }
        }
        if !problems.is_empty() {
            return Err(problems.join("\n"));
        }
        let mut warnings = root.as_ref().map_or_else(Vec::new, |dir| {
            super::personal::load(dir, &mut book, |key, model| {
                sources.insert(key, model);
            })
        });
        let (packs, pack_warnings) = root.as_ref().map_or_else(
            || (HashMap::new(), Vec::new()),
            |dir| super::model_pack::load_dir(dir, &mut book),
        );
        warnings.extend(pack_warnings);
        let size = voxel_pack::chosen_size();
        let default = voxel_pack::default_dir().filter(|d| !layers.contains(d));
        let tile = |path: &str| -> Result<Option<Image>, String> {
            for dir in layers.iter().rev() {
                if let Some(img) = pack_load::preview_tile(dir, size, path)? {
                    return Ok(Some(img.first_frame()));
                }
            }
            if let Some(dir) = default.as_ref().filter(|_| path.starts_with("item/")) {
                return Ok(pack_load::preview_tile(dir, None, path)?.map(|img| img.first_frame()));
            }
            Ok(None)
        };
        let mut icons = HashMap::new();
        if let Some(text) = icon_table(base)? {
            let table: serde_json::Value =
                serde_json::from_str(&text).map_err(|e| format!("models/icons.json · {e}"))?;
            for entry in table["icons"].as_array().into_iter().flatten() {
                if let (Some(key), Some(name)) = (entry["key"].as_str(), entry["texture"].as_str())
                {
                    icons.insert(key.to_string(), name.to_string());
                }
            }
        }
        let mut tiles = HashMap::new();
        for style in Style::ALL {
            let key = style.key();
            let set = TILE_NAMES
                .into_iter()
                .map(|part| {
                    let plain = format!("player_{key}_{part}");
                    let path = icons
                        .get(&format!("base:{plain}"))
                        .cloned()
                        .unwrap_or_else(|| format!("item/{plain}"));
                    tile(&path)
                })
                .collect::<Result<Vec<_>, String>>()?;
            tiles.insert(key, set);
        }
        Ok(Self {
            book,
            tiles,
            root,
            warnings,
            sources,
            packs,
        })
    }
}

/// 图标表：没有就当这个包没有图标。
fn icon_table(dir: &Path) -> Result<Option<String>, String> {
    match mw_pack_index::icons_json(dir) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("models/icons.json · {e}")),
    }
}

fn optional(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{} · {e}", path.display())),
    }
}
