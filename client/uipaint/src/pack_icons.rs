//! 材质包物品图标读取与缺图回退（按 `docs/design/art/item-icons.md` 第 7 节顺序）。
//!
//! 查找顺序：1. 同名 `textures/item/<键>.png`；2. `compose.json` 合成（缓存）；
//! 3. 同名方块的等距小方块；4. 内置默认包同名图标；5. 错误贴图。

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use egui::{Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions};
use mw_items::{ItemId, ItemRegistry};

use crate::compose::PackCompose;
use crate::icons::{FlatIcons, IconSource};
use crate::image::{error_pixels, read_png_rgba, RawImage};

pub use crate::image::IconPixels;
mod compose_from;

/// 错误贴图默认边长。
const ERROR_ICON_SIDE: usize = 16;

type Draw = Box<dyn Fn(&str) -> Option<IconPixels>>;

/// 物品图标最终命中的回退来源（对应 `item-icons.md` 第 7 节）。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IconOrigin {
    /// 1. 当前/玩家包里的同名 `textures/item/<键>.png`。
    PackPng,
    /// 2. 当前/玩家包里 `compose.json` 合成出的图标（已缓存）。
    Composed,
    /// 3. 同名方块的等距小方块。
    BlockIcon,
    /// 4. 内置默认包里的同名图标（玩家包缺图时回退）。
    DefaultPack,
    /// 5. 缺失错误贴图（洋红/黑棋盘格）。
    Error,
}

/// 读取材质包里的物品图标。包目录按顺序叠加，后面的覆盖前面的同名图标；
/// 图标到第一次用到时才读盘、解码、合成和上传，开局开销不随物品总数增长。
pub struct PackIcons {
    ctx: Context,
    active_packs: Vec<PathBuf>,
    compose: Vec<OnceCell<Option<PackCompose>>>,
    default_pack: Option<PathBuf>,
    default_compose: OnceCell<Option<PackCompose>>,
    slots: HashMap<ItemId, Slot>,
    draw: Option<Draw>,
    use_error_texture: bool,
    problems: RefCell<Vec<String>>,
    fallback: FlatIcons,
}

struct Slot {
    name: String,
    files: Vec<PathBuf>,
    default_file: Option<PathBuf>,
    texture: OnceCell<Option<TextureHandle>>,
    origin: Cell<Option<IconOrigin>>,
}

fn icon_files(dir: &Path) -> HashSet<String> {
    let Ok(entries) = std::fs::read_dir(dir.join("textures/item")) else {
        return HashSet::new();
    };
    entries
        .flatten()
        .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".png")?.to_owned()))
        .collect()
}

fn raw_square((side, px): IconPixels) -> RawImage {
    RawImage {
        width: side,
        height: side,
        px,
    }
}

impl PackIcons {
    /// 只记下每个物品的图标在哪个包里，不读图片或组合表。
    pub fn load(ctx: &Context, packs: &[PathBuf], items: &ItemRegistry) -> Self {
        let present: Vec<HashSet<String>> = packs.iter().map(|d| icon_files(d)).collect();
        let slots = items
            .ids()
            .map(|id| {
                let name = items.get(id).icon_name().to_owned();
                let files = packs
                    .iter()
                    .zip(&present)
                    .rev()
                    .filter(|(_, names)| names.contains(&name))
                    .map(|(dir, _)| dir.join("textures/item").join(format!("{name}.png")))
                    .collect();
                (
                    id,
                    Slot {
                        name,
                        files,
                        default_file: None,
                        texture: OnceCell::new(),
                        origin: Cell::new(None),
                    },
                )
            })
            .collect();
        Self {
            ctx: ctx.clone(),
            active_packs: packs.to_vec(),
            compose: packs.iter().map(|_| OnceCell::new()).collect(),
            default_pack: None,
            default_compose: OnceCell::new(),
            slots,
            draw: None,
            use_error_texture: false,
            problems: RefCell::default(),
            fallback: FlatIcons,
        }
    }

    /// 指定步骤 4 的内置默认包目录（玩家包缺图时回退到这里）。
    /// 若该目录已在 `load` 的包列表里，不会重复检查。
    pub fn with_default_pack(mut self, dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        if !self.active_packs.iter().any(|p| p == &dir) {
            let names = icon_files(&dir);
            let item_dir = dir.join("textures/item");
            for slot in self.slots.values_mut() {
                if names.contains(&slot.name) {
                    slot.default_file = Some(item_dir.join(format!("{}.png", slot.name)));
                }
            }
            self.default_pack = Some(dir);
        }
        self
    }

    /// 启用步骤 5 的错误贴图（洋红/黑棋盘格）。未启用时，全部未命中退回平面图标。
    pub fn with_error_texture(mut self) -> Self {
        self.use_error_texture = true;
        self
    }

    /// 生成指定边长的错误贴图（洋红/黑棋盘格）。
    pub fn error_icon(side: usize) -> IconPixels {
        error_pixels(side)
    }

    /// 给包里没有图标和组合规则的物品补图（步骤 3，如等距小方块）。要在画第一个图标前调用。
    pub fn fill(&mut self, draw: impl Fn(&str) -> Option<IconPixels> + 'static) {
        self.draw = Some(Box::new(draw));
    }

    /// 按完整的 1→2→3→4→5 顺序解析任意 `item/<键>` 或 `<键>`，返回命中的来源与像素。
    pub fn resolve(&self, key: &str) -> (IconOrigin, IconPixels) {
        let key = key.strip_prefix("item/").unwrap_or(key);
        let rel = format!("{key}.png");
        let active_files: Vec<PathBuf> = self
            .active_packs
            .iter()
            .rev()
            .map(|d| d.join("textures/item").join(&rel))
            .filter(|p| p.is_file())
            .collect();
        let default_file = self
            .default_pack
            .as_ref()
            .map(|d| d.join("textures/item").join(&rel))
            .filter(|p| p.is_file());
        let (origin, raw) = self
            .resolve_raw(key, &active_files, default_file.as_deref())
            .unwrap_or_else(|| (IconOrigin::Error, raw_square(error_pixels(ERROR_ICON_SIDE))));
        let px = if raw.width == raw.height {
            (raw.width, raw.px)
        } else {
            error_pixels(ERROR_ICON_SIDE)
        };
        (origin, px)
    }

    /// 返回物品图标最终命中的回退来源；尚未加载时会触发按需加载。
    pub fn origin(&self, item: ItemId) -> Option<IconOrigin> {
        let slot = self.slots.get(&item)?;
        let _ = self.texture(item);
        slot.origin.get()
    }

    fn texture(&self, item: ItemId) -> Option<&TextureHandle> {
        let slot = self.slots.get(&item)?;
        slot.texture.get_or_init(|| self.upload(slot)).as_ref()
    }

    fn read_first_png(&self, files: &[PathBuf]) -> Option<RawImage> {
        files.iter().find_map(|path| {
            read_png_rgba(path)
                .map_err(|e| {
                    self.problems
                        .borrow_mut()
                        .push(format!("{}：{e}", path.display()))
                })
                .ok()
        })
    }
}
