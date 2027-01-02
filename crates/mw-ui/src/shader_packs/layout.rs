//! 页面几何：标题区、左侧列表、右侧详情；窄窗口里列表和详情二选一。

use super::body::{self, Block, Line};
use super::{Availability, ShaderPackPage, ShaderPackView, Tab, Target};
use crate::draw::Rect;
use crate::settings::Settings;
use crate::theme::PAD;

const WIDTH: f32 = 842.0;
const HEIGHT: f32 = 568.0;
/// 面板窄于这个宽度时改为列表进入详情。
const NARROW: f32 = 520.0;
pub(super) const ROW_H: f32 = 36.0;
const GAP: f32 = 6.0;

/// 一个能点的区域。
pub(super) struct Hit {
    pub(super) rect: Rect,
    pub(super) target: Target,
    pub(super) enabled: bool,
}

pub(super) struct Layout {
    pub(super) panel: Rect,
    /// 标题下面的状态行。
    pub(super) status: Rect,
    pub(super) list: Option<Rect>,
    pub(super) side: Option<super::sidebar::Sidebar>,
    /// 列表里看得见的行：在 `view.packs` 里的下标和位置。
    pub(super) rows: Vec<(usize, Rect)>,
    pub(super) detail: Option<Rect>,
    /// 详情正文区域、排好的行和看得见的部分。
    pub(super) body: Rect,
    pub(super) lines: Vec<Line>,
    pub(super) placed: Vec<(usize, Rect)>,
    pub(super) hits: Vec<Hit>,
    pub(super) note: Rect,
}

/// 从第 `first` 行起放得下的行。
pub(super) fn place(lines: &[Line], area: Rect, first: usize) -> Vec<(usize, Rect)> {
    let mut y = area.y;
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate().skip(first) {
        let h = body::height(line);
        if y + h > area.bottom() {
            break;
        }
        out.push((i, Rect::new(area.x, y, area.w, h)));
        y += h;
    }
    out
}

/// 能往下滚的最大行号：再往下滚最后一行就离开底部了。
pub(super) fn max_scroll(lines: &[Line], area: Rect) -> usize {
    let mut used = 0.0;
    for (i, line) in lines.iter().enumerate().rev() {
        used += body::height(line);
        if used > area.h {
            return i + 1;
        }
    }
    0
}

/// 把一行等分给几个按钮。
pub(super) fn split(r: Rect, n: usize) -> impl Iterator<Item = Rect> {
    let n = n.max(1);
    let w = ((r.w - GAP * (n - 1) as f32) / n as f32).max(1.0);
    (0..n).map(move |i| Rect::new(r.x + i as f32 * (w + GAP), r.y, w, r.h))
}

impl ShaderPackPage {
    pub(super) fn layout(&self, size: (f32, f32), view: &ShaderPackView, s: &Settings) -> Layout {
        let w = WIDTH.min((size.0 - 12.0).max(240.0));
        let h = HEIGHT.min((size.1 - 12.0).max(200.0));
        let panel = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        let inner = w - 2.0 * PAD;
        let x = panel.x + PAD;
        let mut hits = Vec::new();
        let ready = view.import == Availability::Ready;
        let top = Rect::new(x, panel.y + 28.0, inner, 24.0);
        let buttons = [
            (Target::Add, ready),
            (Target::Refresh, ready),
            (Target::Done, true),
        ];
        for ((target, enabled), rect) in buttons.into_iter().zip(split(top, 3)) {
            hits.push(Hit {
                rect,
                target,
                enabled,
            });
        }
        let status = Rect::new(x, top.bottom() + 4.0, inner, 18.0);
        let note = Rect::new(x, panel.bottom() - 20.0, inner, 16.0);
        let area = Rect::new(
            x,
            status.bottom() + 6.0,
            inner,
            note.y - status.bottom() - 10.0,
        );
        let narrow = w < NARROW;
        let mut list = (!narrow || !self.detail).then(|| {
            let lw = if narrow {
                inner
            } else {
                (inner * 0.29).floor()
            };
            Rect::new(area.x, area.y, lw, area.h)
        });
        let detail = (!narrow || self.detail).then(|| {
            let left = list.map_or(area.x, |l| l.right() + 10.0);
            Rect::new(left, area.y, area.right() - left, area.h)
        });
        let side = (self.tab == Tab::Effects && !narrow)
            .then(|| {
                let pack = self.looking(view, s)?;
                let form = self.editor.forms.get(&pack.key)?;
                super::sidebar::reserve(list.as_mut()?, view.packs.len(), form)
            })
            .flatten();
        let mut rows = Vec::new();
        if let Some(list) = list {
            let visible = ((list.h / ROW_H).floor() as usize).max(1);
            let first = self
                .list_scroll
                .min(view.packs.len().saturating_sub(visible));
            for (n, (i, pack)) in view
                .packs
                .iter()
                .enumerate()
                .skip(first)
                .take(visible)
                .enumerate()
            {
                let r = Rect::new(list.x, list.y + n as f32 * ROW_H, list.w, ROW_H - 2.0);
                rows.push((i, r));
                hits.push(Hit {
                    rect: r,
                    target: Target::Row(pack.key.clone()),
                    enabled: true,
                });
            }
        }
        if let Some(nav) = &side {
            nav.hits(&mut hits);
        }
        let (mut body_r, mut lines, mut placed) = (Rect::new(0.0, 0.0, 0.0, 0.0), vec![], vec![]);
        if let (Some(d), Some(pack)) = (detail, self.looking(view, s)) {
            let mut y = d.y;
            if narrow {
                hits.push(Hit {
                    rect: Rect::new(d.x, y, d.w, 22.0),
                    target: Target::ListBack,
                    enabled: true,
                });
                y += 26.0;
            }
            // 名字和来源占两行。
            y += 36.0;
            let tabs = [Tab::Effects, Tab::Native, Tab::Diagnostics];
            for (tab, rect) in tabs.into_iter().zip(split(Rect::new(d.x, y, d.w, 22.0), 3)) {
                hits.push(Hit {
                    rect,
                    target: Target::Tab(tab),
                    enabled: true,
                });
            }
            y += 28.0;
            let foot = Rect::new(d.x, d.bottom() - 26.0, d.w, 26.0);
            let mut actions = vec![(
                Target::Use,
                pack.status.usable()
                    || (self.editor.forms.contains_key(&pack.key)
                        && pack.status == super::PackStatus::NeedsConsent),
            )];
            if !pack.builtin {
                actions.push((Target::Unregister, true));
                actions.push((Target::Locate, pack.status != super::PackStatus::Missing));
                actions.push((Target::Recheck, true));
            }
            let n = actions.len();
            for ((target, enabled), rect) in actions.into_iter().zip(split(foot, n)) {
                hits.push(Hit {
                    rect,
                    target,
                    enabled,
                });
            }
            body_r = Rect::new(d.x, y, d.w, (foot.y - y - 4.0).max(0.0));
            let mut contents = Vec::new();
            if self.tab == Tab::Effects {
                self.tools(&pack.key, body_r.w, &mut contents);
                self.parameters(&pack.key, body_r.w, side.is_none(), &mut contents);
            } else if self.tab == Tab::Diagnostics && self.editor.selected.is_some() {
                super::editor::guide(&mut contents);
            }
            if !side.as_ref().is_some_and(|s| s.summary.is_some())
                && (self.tab != Tab::Effects
                    || !pack.effects.is_empty()
                    || !self.editor.forms.contains_key(&pack.key))
            {
                contents.extend(body::detail(view, pack, self.tab));
            }
            lines = body::wrap(contents, body_r.w);
            let first = self.body_scroll.min(max_scroll(&lines, body_r));
            placed = place(&lines, body_r, first);
            for &(i, r) in &placed {
                if let Block::Field(f) = &lines[i] {
                    super::fields::hits(f, r, &mut hits);
                }
                if let Block::Buttons(row) = &lines[i] {
                    let r = Rect::new(r.x, r.y + 2.0, r.w, r.h - 4.0);
                    for (b, rect) in row.iter().zip(split(r, row.len())) {
                        hits.push(Hit {
                            rect,
                            target: b.target.clone(),
                            enabled: b.enabled,
                        });
                    }
                }
            }
        }
        Layout {
            panel,
            status,
            list,
            side,
            rows,
            detail,
            body: body_r,
            lines,
            placed,
            hits,
            note,
        }
    }
}
