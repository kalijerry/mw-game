//! 标题主菜单的响应式按钮布局、命中检测、胶囊角落入口和点选结果。
#![forbid(unsafe_code)]

use super::hero::rail_rect;
use super::{Title, TitleAction, CREDITS, ITEMS, TRIALS};
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::skin::Look;
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION};
use crate::widgets::draw_focus_ring;

impl Title {
    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
        self.menu.set_size(size);
        self.manage.set_size(size);
        self.create.set_size(size);
        self.connect.set_size(size);
        self.credits.set_size(size);
        self.trials.set_size(size);
        self.crash.set_size(size);
    }

    /// 手机上该不该叫出软键盘。新建页随时收字，但多数人不填种子，点了输入框才叫。
    pub fn wants_keyboard(&self) -> bool {
        self.is_text_editing()
            && (!self.in_create
                || self
                    .create
                    .field()
                    .contains(self.create.pointer.0, self.create.pointer.1))
    }

    /// 导览栏位置；「玻璃」外观里是一张离开屏幕边的卡片。
    pub(super) fn rail(&self) -> Rect {
        let rail = rail_rect(self.size);
        let compact = Breakpoint::from_size(self.size.0, self.size.1) == Breakpoint::Compact;
        if self.menu.settings.look() == Look::Glass && !compact {
            let gap = 16.0;
            Rect::new(gap, gap, rail.w, (rail.h - 2.0 * gap).max(0.0))
        } else {
            rail
        }
    }

    pub(super) fn row(&self, i: usize) -> Rect {
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        let compact = bp == Breakpoint::Compact;
        let rail = self.rail();
        let pad_x = if compact { 16.0 } else { 28.0 };
        let w = (rail.w - 2.0 * pad_x).max(140.0);
        let header_bottom = if compact {
            rail.y + 68.0
        } else {
            rail.y + (rail.h * 0.11).clamp(32.0, 96.0) + 84.0
        };
        let footer_reserve = if compact { 44.0 } else { 64.0 };
        let primary_extra = if self.has_save && !compact { 8.0 } else { 0.0 };
        let avail_h = rail.bottom() - footer_reserve - header_bottom - primary_extra;
        let rows = ITEMS.len() as f32;
        let gap = ((avail_h - rows * 26.) / (rows - 1.)).clamp(2., if compact { 5. } else { 9. });
        let base_row =
            ((avail_h - gap * (rows - 1.)) / rows).clamp(20.0, if compact { 32.0 } else { 38.0 });

        let mut y = header_bottom;
        for idx in 0..i {
            let h = if idx == 1 && self.has_save {
                base_row + primary_extra
            } else {
                base_row
            };
            y += h + gap;
        }
        let h = if i == 1 && self.has_save {
            base_row + primary_extra
        } else {
            base_row
        };
        Rect::new((rail.x + pad_x).floor(), y.floor(), w.floor(), h.floor())
    }

    pub(super) fn enabled(&self, i: usize) -> bool {
        (i != 1 || self.has_save) && (i != TRIALS || !self.trials.is_empty())
    }

    pub(super) fn credits_rect(&self) -> Rect {
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        let rail = self.rail();
        let pad_x = if bp == Breakpoint::Compact {
            16.0
        } else {
            28.0
        };
        let w = 96.0f32.min((rail.w - 2.0 * pad_x) * 0.46);
        let h = 28.0;
        Rect::new(rail.right() - pad_x - w, rail.bottom() - h - 12.0, w, h)
    }

    pub(super) fn trials_rect(&self) -> Rect {
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        let rail = self.rail();
        let pad_x = if bp == Breakpoint::Compact {
            16.0
        } else {
            28.0
        };
        let w = 116.0f32.min((rail.w - 2.0 * pad_x) * 0.5);
        let h = 28.0;
        Rect::new(rail.x + pad_x, rail.bottom() - h - 12.0, w, h)
    }

    pub(super) fn hit(&self) -> Option<usize> {
        if self.credits_rect().contains(self.pointer.0, self.pointer.1) {
            return Some(CREDITS);
        }
        let trials = self.trials_rect();
        if self.enabled(TRIALS) && trials.contains(self.pointer.0, self.pointer.1) {
            return Some(TRIALS);
        }
        (0..ITEMS.len()).find(|&i| self.row(i).contains(self.pointer.0, self.pointer.1))
    }

    pub(super) fn draw_corner_buttons(&self, out: &mut DrawList, _bp: Breakpoint, _reduced: bool) {
        self.draw_pill(
            out,
            CREDITS,
            self.credits_rect(),
            IconKind::Star,
            "ui.title.credits",
        );
        if self.enabled(TRIALS) {
            self.draw_pill(
                out,
                TRIALS,
                self.trials_rect(),
                IconKind::Process,
                "ui.title.trials",
            );
        }
    }

    fn draw_pill(&self, out: &mut DrawList, item: usize, r: Rect, icon: IconKind, key: &str) {
        let tokens = out.look.tokens();
        let focused = self.focus == Some(item);
        let ptr_hover = r.contains(self.pointer.0, self.pointer.1);
        let hover = focused || ptr_hover;
        let label = crate::i18n::tr(key);
        let rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R4.corners()
        };
        out.fill_rounded(
            r,
            rad,
            if hover {
                tokens.surface_elevated
            } else {
                tokens.surface_recessed.with_alpha(185)
            },
        );
        out.frame_rounded(
            r,
            rad,
            if hover {
                tokens.accent_primary.border
            } else {
                tokens.border_subtle
            },
            1.0,
        );
        out.icon(
            Rect::new(r.x + 8.0, r.y + (r.h - 12.0) * 0.5, 12.0, 12.0),
            icon,
            if hover {
                tokens.accent_primary.fg
            } else {
                tokens.text_secondary
            },
        );
        out.styled_text(
            r.x + 24.0,
            r.y + (r.h - FONT_CAPTION) * 0.5,
            &label,
            FONT_CAPTION,
            FontStyle::Semibold,
            Some((r.w - 30.0).max(20.0)),
            if hover {
                tokens.text_primary
            } else {
                tokens.text_secondary
            },
            Align::Left,
        );
        if focused {
            draw_focus_ring(out, r);
        }
        crate::draw::hint_button(out, r, &label, true, focused, ptr_hover, false);
    }

    pub(super) fn activate(&mut self, item: Option<usize>) -> Vec<TitleAction> {
        let Some(idx) = item else {
            return vec![];
        };
        if !self.enabled(idx) {
            self.sounds.push(crate::ui_audio::UiSound::Denied);
            return vec![];
        }
        match idx {
            0 => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                self.open_create();
                vec![]
            }
            1 => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                vec![TitleAction::Continue]
            }
            2 => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                self.connect.reset();
                self.in_connect = true;
                vec![]
            }
            3 => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                self.in_manage = true;
                vec![]
            }
            4 => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                self.in_settings = true;
                vec![]
            }
            5 => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                vec![TitleAction::FittingRoom]
            }
            6 => {
                self.sounds.push(crate::ui_audio::UiSound::Back);
                vec![TitleAction::Exit]
            }
            CREDITS => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                self.credits.reset();
                self.in_credits = true;
                vec![]
            }
            TRIALS => {
                self.sounds.push(crate::ui_audio::UiSound::Click);
                self.trials.reset();
                self.in_trials = true;
                vec![]
            }
            _ => vec![],
        }
    }

    pub(super) fn open_create(&mut self) {
        self.create.reset();
        self.in_create = true;
    }
}
