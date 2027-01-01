//! 「玻璃」画面页的对照示意与档位开销说明。

mod scene;

use super::{label, Cell, Entry, SettingsPage};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::i18n::{tr, tr_args};
use crate::settings::{Field, Settings, ShaderTier};
use crate::tokens::{Radius, FONT_CAPTION, FONT_H2};
use scene::{draw_scene, Scene};

impl SettingsPage {
    pub(super) fn draw_preview(
        &self,
        out: &mut DrawList,
        rect: Rect,
        entries: &[Entry],
        hovered: Option<usize>,
        s: &Settings,
    ) {
        let tokens = out.look.tokens();
        let radius = Radius::R2.corners();
        out.fill_rounded(rect, radius, tokens.surface_recessed);
        out.frame_rounded(rect, radius, tokens.border_subtle, 1.0);

        let body = rect.inset(10.0);
        let scene_h = (rect.h - 148.0) * 0.5;
        let reference = Rect::new(body.x, body.y + 38.0, body.w, scene_h);
        let selected = Rect::new(body.x, reference.bottom() + 24.0, body.w, scene_h);
        let selected_scene = Scene::selected(s);
        draw_scene(out, reference, Scene::REFERENCE);
        draw_scene(out, selected, selected_scene);

        let tier = s.value_text(Field::Shaders);
        let active = self.dragging.or_else(|| {
            let i = hovered.or_else(|| self.focus.map(|f| f.index))?;
            match entries.get(i)? {
                Entry::Cell(Cell::Field(field)) => Some(*field),
                _ => None,
            }
        });
        let detail = active
            .and_then(|field| {
                let value = tr(selected_scene.effect_key(field)?);
                Some(tr_args(
                    "settings.preview.effect",
                    &[("name", &label(field)), ("value", &value)],
                ))
            })
            .unwrap_or_else(|| tr("settings.preview.cost_context"));
        let text = |out: &mut DrawList, y, value, size, style, color| {
            out.styled_text(
                body.x,
                y,
                value,
                size,
                style,
                Some(body.w),
                color,
                Align::Left,
            );
        };
        text(
            out,
            body.y,
            tr("settings.preview.title"),
            FONT_H2,
            FontStyle::Semibold,
            tokens.text_primary,
        );
        text(
            out,
            reference.y - 16.0,
            tr("settings.preview.reference"),
            FONT_CAPTION,
            FontStyle::Regular,
            tokens.text_secondary,
        );
        text(
            out,
            selected.y - 16.0,
            tr_args("settings.preview.selected", &[("tier", &tier)]),
            FONT_CAPTION,
            FontStyle::Semibold,
            tokens.accent_primary.fg,
        );
        text(
            out,
            selected.bottom() + 8.0,
            detail,
            FONT_CAPTION,
            FontStyle::Regular,
            tokens.text_secondary,
        );
        text(
            out,
            selected.bottom() + 26.0,
            tr_args("settings.preview.cost", &[("tier", &tier)]),
            FONT_CAPTION,
            FontStyle::Semibold,
            tokens.text_primary,
        );
        text(
            out,
            selected.bottom() + 42.0,
            tr(shading_work_key(s.shaders)),
            FONT_CAPTION,
            FontStyle::Regular,
            tokens.text_secondary,
        );
    }
}

// 档位差异沿用 settings/shaders.rs 与 docs/design/foundation/frame-budget.md。
fn shading_work_key(tier: ShaderTier) -> &'static str {
    match tier {
        ShaderTier::Basic => "settings.preview.work_basic",
        ShaderTier::Low => "settings.preview.work_low",
        ShaderTier::Medium => "settings.preview.work_medium",
        ShaderTier::High => "settings.preview.work_high",
        ShaderTier::Top => "settings.preview.work_top",
        ShaderTier::Cinema => "settings.preview.work_cinema",
    }
}
