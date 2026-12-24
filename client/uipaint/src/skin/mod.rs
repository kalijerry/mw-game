//! 从材质包读取 `gui.json` 配色/切边/缩放/图标/外观变体与 `textures/gui/*.png` 像素皮肤贴图。
//!
//! 默认包中被引用的 `textures/gui/*.png` 默认激活并以 `TextureOptions::NEAREST` 上传，
//! 配合三外观变体与场景化回退链提供清晰锐利的像素皮肤；配色覆盖仍仅对相对于默认包
//! 发生变化的语义色生效，确保默认包与内置主题令牌保持一致。

mod draw;
mod parse;
mod resolve;

pub use draw::{nine_slice_quads, nine_slice_quads_snapped};
pub use parse::{parse_hex_color, parse_manifest, GuiElement, GuiIcon, GuiManifest, GuiVariant};
pub use resolve::{element_fallback, icon_kind_key};

use crate::image::read_png_rgba;
use egui::{Color32, ColorImage, TextureHandle, TextureOptions};
use mw_ui::draw::{Color, IconKind};
use mw_ui::skin::Look;
use parse::{default_token_color, load_manifest_file, token_for_color};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// 全局单调递增的皮肤修订号生成器，确保加载默认包或热切换任意材质包时 `PaintCache` 必然失效重绘。
static NEXT_SKIN_REV: AtomicU64 = AtomicU64::new(1);

/// 解析并上传后的材质包界面皮肤。
#[derive(Clone)]
pub struct GuiSkin {
    /// 当前生效的 `gui.json` 元数据。
    pub manifest: GuiManifest,
    /// 与默认包不同的配色覆盖（键为语义色名）。
    color_overrides: HashMap<String, Color>,
    /// 所有被引用的界面贴图句柄与源像素尺寸（含默认包与叠层包）。
    textures: HashMap<String, (TextureHandle, [u32; 2])>,
    /// 来自非默认叠层包（或与默认包字节不同）的贴图名集合，用于三外观覆盖优先级判定。
    overlaid_textures: HashSet<String>,
    /// 单调版本号，供绘制缓存检测皮肤变化。
    revision: u64,
}

impl Default for GuiSkin {
    fn default() -> Self {
        Self {
            manifest: GuiManifest {
                scale: 2.0,
                ..Default::default()
            },
            color_overrides: HashMap::new(),
            textures: HashMap::new(),
            overlaid_textures: HashSet::new(),
            revision: 0,
        }
    }
}

fn scan_gui_pngs(root: &Path, dir: &Path, out: &mut HashMap<String, PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_gui_pngs(root, &path, out);
            continue;
        }
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let Some(rel_str) = rel.to_str() else {
            continue;
        };
        let norm = rel_str.replace('\\', "/");
        if let Some(stem) = norm.strip_suffix(".png") {
            out.insert(stem.to_owned(), path);
        }
    }
}

fn referenced_textures(manifest: &GuiManifest) -> HashSet<String> {
    let mut set = HashSet::new();
    for el in manifest.elements.values() {
        set.insert(el.texture.clone());
    }
    for icon in manifest.icons.values() {
        set.insert(icon.texture.clone());
    }
    for variant in manifest.variants.values() {
        for el in variant.elements.values() {
            set.insert(el.texture.clone());
        }
        for icon in variant.icons.values() {
            set.insert(icon.texture.clone());
        }
    }
    set
}

fn is_overlaid_texture(tex_name: &str, path: &Path, default_dir: Option<&Path>) -> bool {
    let Some(base_dir) = default_dir else {
        return true;
    };
    let base_path = base_dir
        .join("textures/gui")
        .join(format!("{tex_name}.png"));
    match (fs::read(&base_path), fs::read(path)) {
        (Ok(a), Ok(b)) => a != b,
        _ => true,
    }
}

impl GuiSkin {
    /// 按包叠层顺序加载 `gui.json` 与 `textures/gui/*.png`，并以 `default_dir` 作为配色覆盖基线。
    ///
    /// 默认包中被 `elements`、`icons` 或 `variants` 引用的所有 PNG 均会以 `NEAREST` 上传激活。
    pub fn load(ctx: &egui::Context, stack_dirs: &[PathBuf], default_dir: Option<&Path>) -> Self {
        let base_manifest = default_dir
            .and_then(load_manifest_file)
            .unwrap_or(GuiManifest {
                scale: 2.0,
                ..Default::default()
            });
        let mut manifest = base_manifest.clone();
        let mut color_overrides = HashMap::new();
        let mut tex_paths: HashMap<String, PathBuf> = HashMap::new();

        for dir in stack_dirs {
            if let Some(m) = load_manifest_file(dir) {
                manifest.scale = m.scale;
                if m.pad.is_some() {
                    manifest.pad = m.pad;
                }
                if m.border.is_some() {
                    manifest.border = m.border;
                }
                for (k, v) in m.colors {
                    let base = base_manifest
                        .colors
                        .get(&k)
                        .copied()
                        .or_else(|| default_token_color(&k));
                    if base != Some(v) {
                        color_overrides.insert(k.clone(), v);
                    } else {
                        color_overrides.remove(&k);
                    }
                    manifest.colors.insert(k, v);
                }
                for (k, el) in m.elements {
                    manifest.elements.insert(k, el);
                }
                for (k, icon) in m.icons {
                    manifest.icons.insert(k, icon);
                }
                for (vname, variant) in m.variants {
                    let slot = manifest.variants.entry(vname).or_default();
                    for (k, el) in variant.elements {
                        slot.elements.insert(k, el);
                    }
                    for (k, icon) in variant.icons {
                        slot.icons.insert(k, icon);
                    }
                }
            }
            let gui_dir = dir.join("textures/gui");
            scan_gui_pngs(&gui_dir, &gui_dir, &mut tex_paths);
        }

        let referenced = referenced_textures(&manifest);
        let mut textures = HashMap::new();
        let mut overlaid_textures = HashSet::new();
        for (tex_name, path) in tex_paths {
            if !referenced.contains(&tex_name) {
                continue;
            }
            let Ok(img) = read_png_rgba(&path) else {
                continue;
            };
            if is_overlaid_texture(&tex_name, &path, default_dir) {
                overlaid_textures.insert(tex_name.clone());
            }
            let color_img = ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.px);
            let handle = ctx.load_texture(
                format!("mw-gui:{tex_name}"),
                color_img,
                TextureOptions::NEAREST,
            );
            textures.insert(tex_name, (handle, [img.width as u32, img.height as u32]));
        }

        let revision = if !color_overrides.is_empty() || !textures.is_empty() {
            NEXT_SKIN_REV.fetch_add(1, Ordering::Relaxed)
        } else {
            0
        };
        Self {
            manifest,
            color_overrides,
            textures,
            overlaid_textures,
            revision,
        }
    }

    /// 供绘制缓存比对的版本号。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 返回当前生效的配色覆盖数（仅含与默认包不同的项）。
    pub fn color_override_count(&self) -> usize {
        self.color_overrides.len()
    }

    /// 返回当前与默认包不同的配色覆盖映射表（供主题桥同步 `egui::Visuals`）。
    pub fn color_overrides(&self) -> &HashMap<String, Color> {
        &self.color_overrides
    }

    /// 若 `element` 在暗色外观下（含确定性回退链）已有可用皮肤贴图，返回 `true`。
    pub fn has_element_override(&self, element: &str) -> bool {
        self.has_element_for_look(element, Look::Dark)
    }

    /// 若 `element` 在指定外观 `look` 下（含变体与确定性回退链）已有可用皮肤贴图，返回 `true`。
    pub fn has_element_for_look(&self, element: &str, look: Look) -> bool {
        self.resolve_element(element, look).is_some()
    }

    /// 若语义图标 [`IconKind`] 在指定外观 `look` 下已有像素图标贴图，返回 `true`。
    pub fn has_icon_for_look(&self, kind: IconKind, look: Look) -> bool {
        self.resolve_icon(kind, look).is_some()
    }

    /// 按当前外观和 `gui.json` 配色覆盖映射颜色；保留原透明度。
    pub fn remap_color(&self, look: Look, c: Color) -> Color {
        if self.color_overrides.is_empty() {
            return c;
        }
        let Some(key) = token_for_color(look, c) else {
            return c;
        };
        let Some(&over) = self.color_overrides.get(key) else {
            return c;
        };
        over.with_alpha(c.3)
    }

    /// 当材质包覆盖了 `gui.json` 配色时，同步调整原生 `egui::Visuals`。
    pub fn apply_egui_visuals(&self, ctx: &egui::Context) {
        if self.color_overrides.is_empty() {
            return;
        }
        let mut visuals = ctx.global_style().visuals.clone();
        let to_c32 = |c: Color| Color32::from_rgba_unmultiplied(c.0, c.1, c.2, c.3);
        if let Some(&c) = self.color_overrides.get("panel") {
            let c32 = to_c32(c);
            visuals.panel_fill = c32;
            visuals.window_fill = c32;
        }
        if let Some(&c) = self.color_overrides.get("accent") {
            let c32 = to_c32(c);
            visuals.selection.bg_fill = c32;
            visuals.hyperlink_color = c32;
        }
        if let Some(&c) = self.color_overrides.get("text") {
            visuals.widgets.noninteractive.fg_stroke.color = to_c32(c);
        }
        ctx.set_visuals(visuals);
    }
}

#[cfg(test)]
mod tests;
