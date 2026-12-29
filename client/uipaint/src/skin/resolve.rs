//! 场景化 `SkinSpan` 确定性回退链与三外观（暗色 / 浅色 / 经典）变体路由解析。

use super::parse::{GuiElement, GuiIcon};
use super::GuiSkin;
use egui::TextureHandle;
use mw_ui::draw::IconKind;
use mw_ui::skin::Look;

/// 返回语义图标 [`IconKind`] 对应的 `gui.json` 键名（共 24 种）。
pub fn icon_kind_key(kind: IconKind) -> &'static str {
    match kind {
        IconKind::Close => "close",
        IconKind::Search => "search",
        IconKind::Lock => "lock",
        IconKind::Unlock => "unlock",
        IconKind::Gear => "gear",
        IconKind::Power => "power",
        IconKind::Logistics => "logistics",
        IconKind::Fluid => "fluid",
        IconKind::Process => "process",
        IconKind::Vault => "vault",
        IconKind::Warn => "warn",
        IconKind::Success => "success",
        IconKind::Info => "info",
        IconKind::ArrowUp => "arrow_up",
        IconKind::ArrowDown => "arrow_down",
        IconKind::ArrowLeft => "arrow_left",
        IconKind::ArrowRight => "arrow_right",
        IconKind::Star => "star",
        IconKind::Copy => "copy",
        IconKind::Plus => "plus",
        IconKind::Minus => "minus",
        IconKind::Check => "check",
        IconKind::Menu => "menu",
        IconKind::Refresh => "refresh",
    }
}

/// 返回外观对应的 `gui.json` 变体名称（`"dark"` / `"light"` / `"classic"` / `"glass"` / `"high_contrast"`）。
pub(super) fn variant_name(look: Look) -> &'static str {
    match look {
        Look::Dark | Look::Raw => "dark",
        Look::Light => "light",
        Look::Classic => "classic",
        Look::Glass => "glass",
        Look::HighContrast => "high_contrast",
    }
}

/// 场景化 `SkinSpan` 键的确定性单步回退表。
///
/// 装饰与细粒度控件（如 `title_emblem`、`toggle_*`、`scroll_*`、`vital_*`）无泛化回退，
/// 缺图时返回 `None` 以保留精致几何回退绘制。
pub fn element_fallback(element: &str) -> Option<&'static str> {
    match element {
        "panel_menu" | "panel_workbench" | "panel_console" | "panel_enchant" | "panel_forge"
        | "panel_cockpit" | "panel_modal" | "panel_hud" => Some("panel"),
        "toast_frame" | "minimap_frame" | "look_card" | "hotbar_tray" => Some("panel_hud"),
        "hotbar_selected" => Some("slot_selected"),
        "button_primary" | "button_danger" => Some("button"),
        "button_primary_hover" | "button_danger_hover" => Some("button_hover"),
        "button_primary_pressed" | "button_danger_pressed" => Some("button_pressed"),
        "bar_fluid_frame" | "bar_energy_frame" | "bar_xp_bg" | "bar_shield_frame"
        | "bar_elite_frame" => Some("bar_bg"),
        "bar_fluid_fill" | "bar_xp_fill" => Some("bar_progress"),
        _ => None,
    }
}

impl GuiSkin {
    fn loaded_element<'a>(
        &'a self,
        spec: &'a GuiElement,
        require_overlay: bool,
    ) -> Option<(&'a GuiElement, &'a TextureHandle, [u32; 2])> {
        if require_overlay && !self.overlaid_textures.contains(&spec.texture) {
            return None;
        }
        let (handle, size) = self.textures.get(&spec.texture)?;
        Some((spec, handle, *size))
    }

    fn resolve_single_element<'a>(
        &'a self,
        key: &str,
        look: Look,
    ) -> Option<(&'a GuiElement, &'a TextureHandle, [u32; 2])> {
        let vname = variant_name(look);
        let suffixed = format!("{key}_{vname}");
        let variant_spec = self
            .manifest
            .variants
            .get(vname)
            .and_then(|v| v.elements.get(key));
        let suffix_spec = self.manifest.elements.get(&suffixed);
        let base_spec = self.manifest.elements.get(key);

        // 1. 叠层包显式变体 / 后缀变体优先。
        if let Some(hit) = variant_spec.and_then(|s| self.loaded_element(s, true)) {
            return Some(hit);
        }
        if let Some(hit) = suffix_spec.and_then(|s| self.loaded_element(s, true)) {
            return Some(hit);
        }
        // 2. 叠层包基础覆盖（使旧版 v1 材质包覆盖基础槽位时在全部外观下生效）。
        if let Some(hit) = base_spec.and_then(|s| self.loaded_element(s, true)) {
            return Some(hit);
        }
        // 3. 默认包显式变体 / 后缀变体。
        if let Some(hit) = variant_spec.and_then(|s| self.loaded_element(s, false)) {
            return Some(hit);
        }
        if let Some(hit) = suffix_spec.and_then(|s| self.loaded_element(s, false)) {
            return Some(hit);
        }
        // 4. 默认包基础贴图（暗色基线）：仅在 Dark/Raw 下激活；Light/Classic/Glass/HighContrast 无专属变体时
        //    安全回退至 S02–S04 几何绘制，防止浅色文字与暗色面板对比度反转。
        if matches!(look, Look::Dark | Look::Raw) {
            return base_spec.and_then(|s| self.loaded_element(s, false));
        }
        None
    }

    /// 沿确定性回退链与外观变体规则解析 `element` 对应的纹理规格与 GPU 句柄。
    pub(super) fn resolve_element<'a>(
        &'a self,
        element: &str,
        look: Look,
    ) -> Option<(&'a GuiElement, &'a TextureHandle, [u32; 2])> {
        let mut cur = Some(element);
        let mut depth = 0u8;
        while let Some(key) = cur {
            if let Some(hit) = self.resolve_single_element(key, look) {
                return Some(hit);
            }
            depth += 1;
            if depth >= 8 {
                break;
            }
            cur = element_fallback(key);
        }
        None
    }

    fn loaded_icon<'a>(
        &'a self,
        spec: &'a GuiIcon,
        require_overlay: bool,
    ) -> Option<(&'a GuiIcon, &'a TextureHandle, [u32; 2])> {
        if require_overlay && !self.overlaid_textures.contains(&spec.texture) {
            return None;
        }
        let (handle, size) = self.textures.get(&spec.texture)?;
        Some((spec, handle, *size))
    }

    /// 按外观变体与叠层优先级解析 [`IconKind`] 对应的像素图标贴图；未映射时返回 `None`。
    pub(super) fn resolve_icon(
        &self,
        kind: IconKind,
        look: Look,
    ) -> Option<(&GuiIcon, &TextureHandle, [u32; 2])> {
        let key = icon_kind_key(kind);
        let vname = variant_name(look);
        let variant_spec = self
            .manifest
            .variants
            .get(vname)
            .and_then(|v| v.icons.get(key));
        let base_spec = self.manifest.icons.get(key);

        if let Some(hit) = variant_spec.and_then(|s| self.loaded_icon(s, true)) {
            return Some(hit);
        }
        if let Some(hit) = base_spec.and_then(|s| self.loaded_icon(s, true)) {
            return Some(hit);
        }
        if let Some(hit) = variant_spec.and_then(|s| self.loaded_icon(s, false)) {
            return Some(hit);
        }
        base_spec.and_then(|s| self.loaded_icon(s, false))
    }
}
