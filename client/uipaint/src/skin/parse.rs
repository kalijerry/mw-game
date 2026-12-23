//! `gui.json` 解析、语义图标键名映射与配色键映射工具。

use crate::json::{self, Json};
use mw_ui::draw::Color;
use mw_ui::skin::Look;
use mw_ui::theme;
use mw_ui::tokens::ThemeTokens;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// `gui.json` 中单个界面元素的纹理与九宫格切边（上、右、下、左像素）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiElement {
    /// `textures/gui/` 下不含 `.png` 的文件名。
    pub texture: String,
    /// 可选九宫格切边 `[top, right, bottom, left]`（源贴图像素）。
    pub slice: Option<[u16; 4]>,
}

/// `gui.json` 中单个语义图标的贴图映射与着色策略。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiIcon {
    /// `textures/gui/` 下不含 `.png` 的文件名。
    pub texture: String,
    /// 是否按命令颜色着色；`false` 保留原像素多色（仅继承透明度）。
    pub tint: bool,
}

/// `gui.json` 中按外观（`dark` / `light` / `classic`）覆盖的皮肤槽位与图标表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuiVariant {
    /// 该外观下的元素纹理与九宫格切边覆盖。
    pub elements: HashMap<String, GuiElement>,
    /// 该外观下的语义图标贴图覆盖。
    pub icons: HashMap<String, GuiIcon>,
}

/// 解析自 `gui.json` 的元数据（向后兼容 v1 仅含 `colors` 与 18 基础 `elements` 的格式）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuiManifest {
    /// 最近邻放大倍数（默认 `2.0`，高清包可小于 `1.0`）。
    pub scale: f32,
    /// 可选的逻辑像素内边距覆盖。
    pub pad: Option<f32>,
    /// 可选的边框宽度覆盖。
    pub border: Option<f32>,
    /// 语义配色表（如 `"accent"`、`"text"`、`"shadow"`）。
    pub colors: HashMap<String, Color>,
    /// 元素名到纹理/切边定义。
    pub elements: HashMap<String, GuiElement>,
    /// 语义图标名（对应 [`IconKind`]）到像素贴图定义。
    pub icons: HashMap<String, GuiIcon>,
    /// 按外观名（`"dark"` / `"light"` / `"classic"`）分发的变体覆盖表。
    pub variants: HashMap<String, GuiVariant>,
}

/// 解析 `#rrggbb` 或 `#rrggbbaa` 颜色字面量。
pub fn parse_hex_color(raw: &str) -> Result<Color, String> {
    let hex = raw
        .strip_prefix('#')
        .ok_or_else(|| format!("gui.json 颜色缺少 '#'：{raw}"))?;
    if (hex.len() != 6 && hex.len() != 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("gui.json 颜色格式无效：{raw}"));
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|e| e.to_string());
    let a = if hex.len() == 8 { byte(6)? } else { 255 };
    Ok(Color(byte(0)?, byte(2)?, byte(4)?, a))
}

fn as_f32(v: &Json) -> Option<f32> {
    match v {
        Json::Number(n) if n.is_finite() => Some(*n as f32),
        _ => None,
    }
}

fn parse_elements_map(obj: &HashMap<String, Json>) -> HashMap<String, GuiElement> {
    let mut out = HashMap::new();
    for (name, v) in obj {
        let Some(tex) = v.get("texture").and_then(Json::as_str) else {
            continue;
        };
        let slice = v.get("slice").and_then(Json::as_array).and_then(|arr| {
            if arr.len() != 4 {
                return None;
            }
            let mut s = [0u16; 4];
            for (dst, src) in s.iter_mut().zip(arr) {
                let n = as_f32(src)?;
                if n < 0.0 || n > f32::from(u16::MAX) {
                    return None;
                }
                *dst = n.round() as u16;
            }
            Some(s)
        });
        out.insert(
            name.clone(),
            GuiElement {
                texture: tex.to_owned(),
                slice,
            },
        );
    }
    out
}

fn parse_icons_map(obj: &HashMap<String, Json>) -> HashMap<String, GuiIcon> {
    let mut out = HashMap::new();
    for (name, v) in obj {
        if let Some(tex) = v.as_str() {
            out.insert(
                name.clone(),
                GuiIcon {
                    texture: tex.to_owned(),
                    tint: false,
                },
            );
        } else if let Some(tex) = v.get("texture").and_then(Json::as_str) {
            let tint = v.get("tint").and_then(Json::as_bool).unwrap_or(false);
            out.insert(
                name.clone(),
                GuiIcon {
                    texture: tex.to_owned(),
                    tint,
                },
            );
        }
    }
    out
}

/// 解析一份 `gui.json` 文本。缺省字段保留默认值，完全兼容 v1 格式。
pub fn parse_manifest(text: &str) -> Result<GuiManifest, String> {
    let root = json::parse(text)?;
    let mut out = GuiManifest {
        scale: root
            .get("scale")
            .and_then(as_f32)
            .filter(|&s| s > 0.0)
            .unwrap_or(2.0),
        pad: root.get("pad").and_then(as_f32).filter(|&v| v >= 0.0),
        border: root.get("border").and_then(as_f32).filter(|&v| v >= 0.0),
        ..Default::default()
    };
    if let Some(colors) = root.get("colors").and_then(Json::as_object) {
        for (k, v) in colors {
            if let Some(s) = v.as_str() {
                out.colors.insert(k.clone(), parse_hex_color(s)?);
            }
        }
    }
    if let Some(elements) = root.get("elements").and_then(Json::as_object) {
        out.elements = parse_elements_map(elements);
    }
    if let Some(icons) = root.get("icons").and_then(Json::as_object) {
        out.icons = parse_icons_map(icons);
    }
    if let Some(variants) = root.get("variants").and_then(Json::as_object) {
        for (vname, vobj) in variants {
            let mut variant = GuiVariant::default();
            if let Some(elems) = vobj.get("elements").and_then(Json::as_object) {
                variant.elements = parse_elements_map(elems);
            }
            if let Some(icons) = vobj.get("icons").and_then(Json::as_object) {
                variant.icons = parse_icons_map(icons);
            }
            out.variants.insert(vname.clone(), variant);
        }
    }
    Ok(out)
}

pub(super) fn load_manifest_file(dir: &Path) -> Option<GuiManifest> {
    let text = fs::read_to_string(dir.join("gui.json")).ok()?;
    match parse_manifest(&text) {
        Ok(m) => Some(m),
        Err(e) => {
            eprintln!("材质包界面皮肤：{}/{e}", dir.display());
            None
        }
    }
}

pub(super) fn default_token_color(key: &str) -> Option<Color> {
    let dark = &ThemeTokens::DARK;
    Some(match key {
        "accent" => theme::ACCENT,
        "accent_dim" => theme::ACCENT_DIM,
        "energy" => theme::ENERGY,
        "good" => theme::GOOD,
        "panel" => theme::PANEL,
        "panel_light" => theme::PANEL_LIGHT,
        "shadow" => theme::PANEL_EDGE,
        "slot" => theme::SLOT,
        "slot_hover" => theme::SLOT_HOVER,
        "text" => theme::TEXT,
        "text_dim" => theme::TEXT_DIM,
        "tip_bg" => theme::TIP_BG,
        "warn" => theme::WARN,
        "surface.base" => dark.surface_base,
        "surface.console" => dark.surface_console,
        "surface.elevated" => dark.surface_elevated,
        "surface.recessed" => dark.surface_recessed,
        "border.subtle" => dark.border_subtle,
        "border.default" => dark.border_default,
        "border.focus" => dark.border_focus,
        "text.primary" => dark.text_primary,
        "text.secondary" => dark.text_secondary,
        "accent.primary" => dark.accent_primary.fg,
        "accent.dim" => dark.accent_dim,
        "func.power" => dark.func_power.fg,
        "func.logistics" => dark.func_logistics.fg,
        "func.fluid" => dark.func_fluid.fg,
        "func.process" => dark.func_process.fg,
        "func.vault" => dark.func_vault.fg,
        "func.danger" => dark.func_danger.fg,
        _ => return None,
    })
}

pub(super) fn token_for_color(look: Look, c: Color) -> Option<&'static str> {
    let rgb = |t: Color| (t.0, t.1, t.2) == (c.0, c.1, c.2);
    if let Some(p) = look.palette() {
        let hit = [
            (p.accent, "accent"),
            (p.accent_dim, "accent_dim"),
            (p.ink, "text"),
            (p.dim, "text_dim"),
            (p.edge, "shadow"),
            (p.panel, "panel"),
            (p.well, "slot"),
            (p.well_hover, "slot_hover"),
            (p.good, "good"),
            (p.warn, "warn"),
            (p.energy_ink, "energy"),
        ]
        .into_iter()
        .find_map(|(col, key)| rgb(col).then_some(key));
        if hit.is_some() {
            return hit;
        }
        let t = ThemeTokens::for_look(look);
        return [
            (t.surface_console, "panel"),
            (t.border_subtle, "panel_light"),
            (t.func_fluid.fg, "func.fluid"),
            (t.func_process.fg, "func.process"),
            (t.func_vault.fg, "func.vault"),
        ]
        .into_iter()
        .find_map(|(col, key)| rgb(col).then_some(key));
    }
    [
        (theme::ACCENT, "accent"),
        (theme::ACCENT_DIM, "accent_dim"),
        (theme::ENERGY, "energy"),
        (theme::GOOD, "good"),
        (theme::PANEL, "panel"),
        (theme::PANEL_LIGHT, "panel_light"),
        (theme::PANEL_EDGE, "shadow"),
        (theme::SLOT, "slot"),
        (theme::SLOT_HOVER, "slot_hover"),
        (theme::TEXT, "text"),
        (theme::TEXT_DIM, "text_dim"),
        (theme::TIP_BG, "tip_bg"),
        (theme::WARN, "warn"),
    ]
    .into_iter()
    .find_map(|(col, key)| rgb(col).then_some(key))
}
