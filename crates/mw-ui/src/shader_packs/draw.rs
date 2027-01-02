//! 页面和授权框的绘制。

use super::body::{Block, Line, Tone};
use super::layout::{split, Layout};
use super::{FileRole, PackRow, ShaderPackPage, ShaderPackView, Tab, Target};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::i18n::{tr, tr_args};
use crate::settings::Settings;
use crate::skin::Look;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION, FONT_H2};
use crate::widgets::{draw_button, draw_focus_ring, ButtonOptions, ButtonState, ButtonVariant};

#[allow(clippy::too_many_arguments)]
pub(super) fn text(out: &mut DrawList, r: Rect, s: impl Into<String>, size: f32, tone: Tone) {
    let tokens = out.look.tokens();
    let (color, style) = match tone {
        Tone::Normal => (tokens.text_primary, FontStyle::Regular),
        Tone::Muted => (tokens.text_secondary, FontStyle::Regular),
        Tone::Heading => (tokens.text_primary, FontStyle::Semibold),
        Tone::Warn => (tokens.accent_primary.fg, FontStyle::Semibold),
    };
    out.styled_text(
        r.x,
        r.y,
        s.into(),
        size,
        style,
        Some(r.w),
        color,
        Align::Left,
    );
}

fn panel(out: &mut DrawList, r: Rect) {
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let corners = if classic {
        Radius::R0.corners()
    } else {
        Radius::R3.corners()
    };
    out.skin("panel_menu", r, |out| {
        out.fill_rounded(r, corners, tokens.surface_base);
        if !classic {
            out.highlight_edge(r, corners, tokens.border_highlight);
        }
        out.frame_rounded(r, corners, tokens.border_default, 1.5);
    });
}

pub(super) fn button(
    out: &mut DrawList,
    r: Rect,
    label: &str,
    variant: ButtonVariant,
    (hover, focused, enabled): (bool, bool, bool),
    reduced: bool,
) {
    let opts = ButtonOptions {
        variant,
        state: ButtonState {
            hover: hover && enabled,
            focused,
            enabled,
            ..ButtonState::default()
        },
        reduced_motion: reduced,
        ..ButtonOptions::default()
    };
    draw_button(out, r, label, &opts);
}

fn lines(out: &mut DrawList, all: &[Line], placed: &[(usize, Rect)]) {
    for &(i, r) in placed {
        match &all[i] {
            Block::Text(s, tone) => text(out, r, s, FONT_BODY, *tone),
            Block::Field(f) => super::fields::draw(out, r, f),
            _ => {}
        }
    }
}

fn label(target: &Target, g: &Layout) -> String {
    let key = match target {
        Target::Field(id, part) => return super::fields::label(g, id, *part),
        Target::Group(i) if g.side.is_some() => return super::sidebar::label(g, *i),
        Target::Add => "shaderpack.button.add",
        Target::Refresh => "shaderpack.button.refresh",
        Target::Done => "shaderpack.button.done",
        Target::ListBack => "shaderpack.button.list",
        Target::Tab(Tab::Effects) => "shaderpack.tab.effects",
        Target::Tab(Tab::Native) => "shaderpack.tab.native",
        Target::Tab(Tab::Diagnostics) => "shaderpack.tab.diagnostics",
        Target::Use => "shaderpack.button.use",
        Target::Unregister => "shaderpack.button.unregister",
        Target::Locate => "shaderpack.button.locate",
        Target::Recheck => "shaderpack.button.recheck",
        Target::Row(_) => return String::new(),
        _ => {
            return g
                .lines
                .iter()
                .filter_map(|l| match l {
                    Block::Buttons(row) => row.iter().find(|b| b.target == *target),
                    _ => None,
                })
                .map(|b| b.label.clone())
                .next()
                .unwrap_or_default();
        }
    };
    tr(key)
}

fn pack_name<'a>(view: &'a ShaderPackView, key: &'a str) -> &'a str {
    view.packs
        .iter()
        .find(|p| p.key == key)
        .map_or(key, |p| p.name.as_str())
}

impl ShaderPackPage {
    /// 绘制页面；授权框开着时盖在最上面。
    pub(crate) fn draw(
        &self,
        size: (f32, f32),
        pointer: (f32, f32),
        s: &Settings,
        out: &mut DrawList,
    ) {
        let view = self.view(s);
        let g = self.layout(size, &view, s);
        let reduced = s.accessibility.reduces_motion();
        let tokens = out.look.tokens();
        let hover = |r: Rect| self.dialog.is_none() && r.contains(pointer.0, pointer.1);
        panel(out, g.panel);
        text(
            out,
            Rect::new(g.status.x, g.panel.y + 8.0, g.status.w, 20.0),
            tr("shaderpack.title"),
            FONT_H2,
            Tone::Heading,
        );
        self.draw_status(out, &g, &view, s);
        let looking = self.looking(&view, s);
        for &(i, r) in &g.rows {
            let pack = &view.packs[i];
            let on = looking.is_some_and(|p| p.key == pack.key);
            let bg = if on || hover(r) {
                tokens.surface_elevated
            } else {
                tokens.surface_recessed.with_alpha(150)
            };
            out.fill_rounded(r, Radius::R0.corners(), bg);
            let border = if on {
                tokens.accent_primary.fg
            } else {
                tokens.border_subtle
            };
            out.frame_rounded(r, Radius::R0.corners(), border, 1.0);
            draw_row(out, r, pack);
        }
        if let (Some(d), Some(pack)) = (g.detail, looking) {
            let y = if g.list.is_none() { d.y + 26.0 } else { d.y };
            let mut name = pack.name.clone();
            if !pack.version.is_empty() {
                name = format!("{name}  {}", pack.version);
            }
            text(
                out,
                Rect::new(d.x, y, d.w, 18.0),
                name,
                FONT_BODY,
                Tone::Heading,
            );
            text(
                out,
                Rect::new(d.x, y + 18.0, d.w, 16.0),
                pack.source.clone(),
                FONT_CAPTION,
                Tone::Muted,
            );
            out.with_clip(g.body, |out| lines(out, &g.lines, &g.placed));
            super::sidebar::scroll(out, g.body, &g.placed, g.lines.len());
        }
        super::sidebar::summary(out, &g, &view);
        for h in &g.hits {
            if matches!(h.target, Target::Row(_)) {
                if self.focus.as_ref() == Some(&h.target) {
                    draw_focus_ring(out, h.rect);
                }
                continue;
            }
            if super::fields::draw_choice(out, &g, h, &self.focus, hover(h.rect), reduced) {
                continue;
            }
            let variant = match h.target {
                Target::Tab(t) if t == self.tab => ButtonVariant::Primary,
                Target::Group(i) if i == self.editor.group => ButtonVariant::Primary,
                Target::Config(super::ConfigAction::Save) if h.enabled => ButtonVariant::Primary,
                Target::Group(_) | Target::Tab(_) => ButtonVariant::Ghost,
                _ => ButtonVariant::Secondary,
            };
            let state = (
                hover(h.rect),
                self.focus.as_ref() == Some(&h.target),
                h.enabled,
            );
            if super::fields::toggle(out, &g, h, state, reduced) {
                continue;
            }
            button(out, h.rect, &label(&h.target, &g), variant, state, reduced);
            self.track(out, &g, h, pointer.0);
        }
        if !self.note.is_empty() {
            text(out, g.note, self.note.clone(), FONT_CAPTION, Tone::Warn);
        }
        self.draw_dialog(size, pointer, &view, reduced, out);
    }

    fn draw_status(&self, out: &mut DrawList, g: &Layout, view: &ShaderPackView, s: &Settings) {
        let mut used = view.in_use.as_deref().map_or_else(
            || tr("shaderpack.unknown"),
            |k| pack_name(view, k).to_owned(),
        );
        if view.basic_only {
            used = format!("{used} · {}", tr("shaderpack.status.basic_only"));
        }
        let backend = if view.backend.is_empty() {
            tr("shaderpack.unknown")
        } else {
            view.backend.clone()
        };
        let parts = [
            tr_args(
                "shaderpack.head.selected",
                &[("name", pack_name(view, self.selected(s)))],
            ),
            tr_args("shaderpack.head.in_use", &[("name", &used)]),
            tr_args("shaderpack.head.backend", &[("name", &backend)]),
        ];
        for (part, r) in parts.into_iter().zip(split(g.status, 3)) {
            text(out, r, part, FONT_CAPTION, Tone::Muted);
        }
    }

    fn draw_dialog(
        &self,
        size: (f32, f32),
        pointer: (f32, f32),
        view: &ShaderPackView,
        reduced: bool,
        out: &mut DrawList,
    ) {
        let (Some(d), Some(g)) = (self.dialog.as_ref(), self.dialog_layout(size, view)) else {
            return;
        };
        let tokens = out.look.tokens();
        out.fill(Rect::new(0.0, 0.0, size.0, size.1), tokens.bg_scrim);
        panel(out, g.panel);
        text(
            out,
            Rect::new(g.body.x, g.panel.y + 9.0, g.body.w, 20.0),
            g.title.clone(),
            FONT_H2,
            Tone::Heading,
        );
        out.with_clip(g.body, |out| lines(out, &g.lines, &g.placed));
        super::sidebar::scroll(out, g.body, &g.placed, g.lines.len());
        for (i, &(_, r, key)) in g.buttons.iter().enumerate() {
            let state = (r.contains(pointer.0, pointer.1), d.focus == i, true);
            button(out, r, &tr(key), ButtonVariant::Secondary, state, reduced);
        }
    }
}

fn draw_row(out: &mut DrawList, r: Rect, pack: &PackRow) {
    let inner = Rect::new(r.x + 6.0, r.y + 2.0, r.w - 12.0, 18.0);
    text(out, inner, pack.name.clone(), FONT_BODY, Tone::Heading);
    let mut state = tr(pack.status.key());
    // 原生代码用文字标出，不只靠颜色。
    if !pack.libraries.is_empty() {
        let mains = pack.libraries.len().to_string();
        let deps: std::collections::BTreeSet<&str> = pack
            .libraries
            .iter()
            .flat_map(|l| l.files.iter())
            .filter(|f| f.role == FileRole::Dependency)
            .map(|f| f.path.as_str())
            .collect();
        let deps = deps.len().to_string();
        let counts = [("main", mains.as_str()), ("deps", deps.as_str())];
        let native = tr_args("shaderpack.row.native", &counts);
        state = format!("{state} · {native}");
    }
    let below = Rect::new(inner.x, r.y + 19.0, inner.w, 14.0);
    text(out, below, state, FONT_CAPTION, Tone::Muted);
}
