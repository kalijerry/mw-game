//! 从材质包读取 `gui.json` 配色/切边/缩放与 `textures/gui/*.png` 九宫格皮肤贴图。
//!
//! 只对相对于默认包发生变化的配色或贴图启用覆盖：默认包未修改时画面与内置样式完全一致，
//! 玩家编辑或叠层替换 `gui.json` 或 `textures/gui/` 后立即生效。

mod parse;

pub use parse::{parse_hex_color, parse_manifest, GuiElement, GuiManifest};

use crate::image::read_png_rgba;
use egui::{pos2, Color32, ColorImage, Mesh, Painter, Rect, TextureHandle, TextureOptions};
use mw_ui::draw::Color;
use mw_ui::skin::Look;
use parse::{default_token_color, load_manifest_file, token_for_color};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// 全局单调递增的皮肤修订号生成器，确保热切换任意自定义材质包时 `PaintCache` 必然失效重绘。
static NEXT_SKIN_REV: AtomicU64 = AtomicU64::new(1);

/// 解析并上传后的材质包界面皮肤。
pub struct GuiSkin {
    /// 当前生效的 `gui.json` 元数据。
    pub manifest: GuiManifest,
    /// 与默认包不同的配色覆盖（键为语义色名）。
    color_overrides: HashMap<String, Color>,
    /// 与默认包不同（或来自叠层）的贴图句柄与尺寸。
    textures: HashMap<String, (TextureHandle, [u32; 2])>,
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
            revision: 0,
        }
    }
}

/// 生成九宫格（或整图）的 `(目标矩形, UV 矩形)` 列表，自动在窄矩形上收缩切边防止翻转。
pub fn nine_slice_quads(
    rect: Rect,
    tex_size: [u32; 2],
    slice: Option<[u16; 4]>,
    scale: f32,
) -> Vec<(Rect, Rect)> {
    let full_uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let Some([top, right, bottom, left]) = slice else {
        return vec![(rect, full_uv)];
    };
    let (tw, th) = (tex_size[0] as f32, tex_size[1] as f32);
    if tw <= 0.0 || th <= 0.0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return Vec::new();
    }
    let sx = scale.max(0.25);
    let (l, r, t, b) = (
        f32::from(left),
        f32::from(right),
        f32::from(top),
        f32::from(bottom),
    );
    let (mut dl, mut dr) = (l * sx, r * sx);
    let (mut dt, mut db) = (t * sx, b * sx);
    if dl + dr > rect.width() {
        let k = rect.width() / (dl + dr);
        dl *= k;
        dr *= k;
    }
    if dt + db > rect.height() {
        let k = rect.height() / (dt + db);
        dt *= k;
        db *= k;
    }
    let xs = [
        rect.left(),
        rect.left() + dl,
        rect.right() - dr,
        rect.right(),
    ];
    let ys = [
        rect.top(),
        rect.top() + dt,
        rect.bottom() - db,
        rect.bottom(),
    ];
    let us = [
        0.0,
        (l / tw).clamp(0.0, 1.0),
        ((tw - r) / tw).clamp(0.0, 1.0),
        1.0,
    ];
    let vs = [
        0.0,
        (t / th).clamp(0.0, 1.0),
        ((th - b) / th).clamp(0.0, 1.0),
        1.0,
    ];
    let mut quads = Vec::with_capacity(9);
    for iy in 0..3 {
        for ix in 0..3 {
            let dst = Rect::from_min_max(pos2(xs[ix], ys[iy]), pos2(xs[ix + 1], ys[iy + 1]));
            let uv = Rect::from_min_max(pos2(us[ix], vs[iy]), pos2(us[ix + 1], vs[iy + 1]));
            if dst.width() > 0.0 && dst.height() > 0.0 && uv.width() > 0.0 && uv.height() > 0.0 {
                quads.push((dst, uv));
            }
        }
    }
    quads
}

impl GuiSkin {
    /// 按包叠层顺序加载 `gui.json` 与 `textures/gui/*.png`，并以 `default_dir` 作为未修改基线。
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
            }
            let gui_dir = dir.join("textures/gui");
            if let Ok(entries) = fs::read_dir(&gui_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if let Some(stem) = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .and_then(|n| n.strip_suffix(".png"))
                    {
                        tex_paths.insert(stem.to_owned(), path);
                    }
                }
            }
        }
        let mut textures = HashMap::new();
        let active_names: HashSet<String> = manifest.elements.keys().cloned().collect();
        for (tex_name, path) in tex_paths {
            let is_default_identical = default_dir
                .map(|d| d.join("textures/gui").join(format!("{tex_name}.png")))
                .and_then(|bp| match (fs::read(&bp), fs::read(&path)) {
                    (Ok(a), Ok(b)) => Some(a == b),
                    _ => None,
                })
                .unwrap_or(false);
            if is_default_identical {
                continue;
            }
            if !active_names.contains(&tex_name)
                && !manifest.elements.values().any(|e| e.texture == tex_name)
            {
                continue;
            }
            let Ok(img) = read_png_rgba(&path) else {
                continue;
            };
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

    /// 若 `element` 对应的皮肤贴图已被覆盖，返回 `true`。
    pub fn has_element_override(&self, element: &str) -> bool {
        self.manifest
            .elements
            .get(element)
            .is_some_and(|e| self.textures.contains_key(&e.texture))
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

    /// 将 `element` 的皮肤贴图按九宫格（或整图）画进 `rect`。未覆盖时返回 `false`。
    pub fn paint_element(&self, painter: &Painter, rect: Rect, element: &str, scale: f32) -> bool {
        let Some(spec) = self.manifest.elements.get(element) else {
            return false;
        };
        let Some((handle, size)) = self.textures.get(&spec.texture) else {
            return false;
        };
        let draw_scale = (self.manifest.scale * (scale / 2.0)).max(0.25);
        let quads = nine_slice_quads(rect, *size, spec.slice, draw_scale);
        if quads.is_empty() {
            return false;
        }
        let mut mesh = Mesh::with_texture(handle.id());
        for (dst, uv) in quads {
            mesh.add_rect_with_uv(dst, uv, Color32::WHITE);
        }
        painter.add(egui::Shape::mesh(mesh));
        true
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
