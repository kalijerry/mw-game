//! 查询栏页码与玻璃外观的可点击分页条。

use super::{DockView, LookupDock, BAR};
use crate::draw::{hint_slider, Align, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::theme::TITLE_SIZE;
use crate::ui_audio::UiSound;

fn track_area(rect: Rect) -> Rect {
    let margin = BAR + 6.0;
    Rect::new(rect.x + margin, rect.y, rect.w - 2.0 * margin, BAR)
}

impl LookupDock {
    pub(super) fn draw_page_number(
        &self,
        rect: Rect,
        pages: usize,
        empty: bool,
        out: &mut DrawList,
    ) {
        let area = track_area(rect);
        let glass = out.look == Look::Glass && area.w > 0.0;
        let enabled = glass && pages > 1;
        self.page_track.set(enabled.then_some(area));

        let (current, total) = if glass && empty {
            (0, 0)
        } else {
            (self.page.min(pages - 1) + 1, pages)
        };
        let label = format!("{current}/{total}");
        let tokens = out.look.tokens();
        if glass {
            let (x, y) = self.pointer;
            let hover = enabled && area.contains(x, y);
            let track = Rect::new(area.x, area.bottom() - 4.0, area.w, 3.0);
            let fraction = current as f32 / total.max(1) as f32;
            let base = if hover {
                tokens.text_secondary
            } else {
                tokens.border_subtle
            };
            out.fill(track, base);
            if total > 0 {
                let fill = Rect::new(track.x, track.y, track.w * fraction, track.h);
                out.fill(fill, tokens.accent_primary.fg);
            }
            hint_slider(out, area, fraction, &label, enabled, hover, false);
        }
        out.styled_text(
            rect.x + rect.w / 2.0,
            rect.y + if glass { 2.0 } else { 6.0 },
            label,
            TITLE_SIZE,
            FontStyle::MonoNumeric,
            Some(if glass { area.w } else { area.w.max(32.0) }),
            tokens.text_primary,
            Align::Center,
        );
    }

    pub(super) fn press_page_track(
        &mut self,
        rect: Rect,
        view: DockView<'_>,
        marks: &[String],
    ) -> bool {
        let (x, y) = self.pointer;
        let Some(area) = self.page_track.get() else {
            return false;
        };
        if area != track_area(rect) || !area.contains(x, y) {
            return false;
        }
        let pages = self.pages(rect, view, marks);
        if pages > 1 {
            let fraction = (x - area.x) / area.w;
            let target = ((fraction * pages as f32) as usize).min(pages - 1);
            if target != self.page.min(pages - 1) {
                self.push_sound(UiSound::Tab);
            }
            self.page = target;
        }
        true
    }
}
