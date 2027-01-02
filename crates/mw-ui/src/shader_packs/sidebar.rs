//! 在宽屏下借用包列表下方空间放置参数分组和实际运行状态。

use super::body::Tone;
use super::draw::text;
use super::layout::{split, Hit, Layout, ROW_H};
use super::{PackForm, ShaderPackView, Target};
use crate::draw::{DrawList, Rect};
use crate::i18n::tr_args;
use crate::tokens::{FONT_BODY, FONT_CAPTION};

pub(super) struct Sidebar {
    pub(super) labels: Vec<String>,
    start: Rect,
    pub(super) summary: Option<Rect>,
}

pub(super) fn reserve(list: &mut Rect, count: usize, form: &PackForm) -> Option<Sidebar> {
    let labels: Vec<_> = form.groups.iter().map(|g| g.label.clone()).collect();
    let height = labels.len().div_ceil(2) as f32 * 28.0 + 10.0;
    let spare = list.h - height;
    if list.w < 192.0 || labels.is_empty() || spare < 3.0 * ROW_H {
        return None;
    }
    let bottom = list.bottom();
    let summary =
        (spare >= 3.0 * ROW_H + 133.0).then(|| Rect::new(list.x, bottom - 133.0, list.w, 133.0));
    let capacity = ((summary.map_or(bottom, |r| r.y) - list.y - height) / ROW_H).floor();
    list.h = capacity.min(count.max(3) as f32) * ROW_H;
    let start = Rect::new(list.x, list.bottom() + 8.0, list.w, 24.0);
    Some(Sidebar {
        labels,
        start,
        summary,
    })
}

impl Sidebar {
    pub(super) fn hits(&self, out: &mut Vec<Hit>) {
        let mut row = self.start;
        for (i, group) in self.labels.chunks(2).enumerate() {
            for (j, rect) in split(row, 2).take(group.len()).enumerate() {
                out.push(Hit {
                    rect,
                    enabled: true,
                    target: Target::Group(2 * i + j),
                });
            }
            row.y += 28.0;
        }
    }
}

pub(super) fn summary(out: &mut DrawList, g: &Layout, view: &ShaderPackView) {
    if let Some(list) = g.list {
        scroll(out, list, &g.rows, view.packs.len());
    }
    let Some(mut row) = g.side.as_ref().and_then(|s| s.summary) else {
        return;
    };
    let Some(p) = view
        .packs
        .iter()
        .find(|p| Some(&p.key) == view.in_use.as_ref())
    else {
        return;
    };
    let Some(size) = p.effects.first() else {
        return;
    };
    let tokens = out.look.tokens();
    row.h = 1.0;
    out.fill(row, tokens.border_default);
    row.h = 18.0;
    row.y += 9.0;
    text(
        out,
        row,
        format!("{} · {}", p.name, size.name),
        FONT_CAPTION,
        Tone::Muted,
    );
    row.y += 18.0;
    text(out, row, &size.state, FONT_BODY, Tone::Heading);
    row.y += 5.0;
    for effect in p.effects.iter().skip(1).take(4) {
        row.y += 19.0;
        let item = tr_args(
            "shaderpack.pair",
            &[("name", &effect.name), ("value", &effect.state)],
        );
        text(out, row, item, FONT_CAPTION, Tone::Normal);
    }
}

pub(super) fn scroll(out: &mut DrawList, r: Rect, visible: &[(usize, Rect)], total: usize) {
    if visible.len() < total {
        let track = Rect::new(r.right() + 2.0, r.y, 5.0, r.h);
        crate::widgets::scrollbar(
            out,
            track,
            visible.first().map_or(0, |p| p.0),
            total,
            visible.len(),
            false,
        );
    }
}

pub(super) fn label(g: &Layout, i: usize) -> String {
    g.side
        .as_ref()
        .and_then(|s| s.labels.get(i))
        .cloned()
        .unwrap_or_default()
}
