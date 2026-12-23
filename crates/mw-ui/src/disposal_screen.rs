//! 销毁器与排液槽工控页：危险确认按钮使用绯红防护变体，回车不提交。

use crate::action::UiAction;
use crate::console_frame::{
    draw_console_button, draw_console_card, draw_console_panel, draw_console_scrim,
};
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::i18n::{tr, tr_args};
use crate::input::{Button, Key, UiEvent};
use crate::theme::PAD;
use crate::tokens::{FONT_BODY, FONT_CAPTION};
use crate::ui_audio::UiSound;
use crate::widgets::ButtonVariant;

pub struct Screen {
    size: (f32, f32),
    rect: Rect,
    pointer: (f32, f32),
    held: Option<String>,
    stacks: u8,
    lost: Option<[u64; 2]>,
    sounds: Vec<UiSound>,
}

impl Screen {
    pub fn new(size: (f32, f32), held: Option<String>, stacks: u8) -> Self {
        let w = 392.0;
        let h = 162.0;
        Self {
            size,
            rect: Rect::new(
                ((size.0 - w) / 2.).max(0.),
                ((size.1 - h) / 2.).max(0.),
                w,
                h,
            ),
            pointer: (-1., -1.),
            held,
            stacks,
            lost: None,
            sounds: Vec::new(),
        }
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub fn sink(size: (f32, f32), held: Option<String>, buckets: u8, lost: [u64; 2]) -> Self {
        let mut screen = Self::new(size, held, buckets);
        screen.lost = Some(lost);
        screen.rect.h += 52.;
        screen.rect.y = ((size.1 - screen.rect.h) / 2.).max(0.);
        screen
    }

    fn controls(&self) -> [(Rect, bool, &'static str); 3] {
        let x = self.rect.x + PAD;
        let w = self.rect.w - 2. * PAD;
        let y = self.rect.bottom() - 76.;
        [
            (
                Rect::new(x, y, w / 2. - 3., 26.),
                self.held.is_some(),
                "ui.disposal.confirm",
            ),
            (
                Rect::new(x + w / 2. + 3., y, w / 2. - 3., 26.),
                self.stacks > 0,
                "ui.disposal.recover",
            ),
            (Rect::new(x, y + 32., w, 26.), true, "ui.label.close"),
        ]
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                for (i, (rect, active, _)) in self.controls().iter().enumerate() {
                    if rect.contains(self.pointer.0, self.pointer.1) {
                        if !*active {
                            self.sounds.push(UiSound::Denied);
                            return vec![];
                        }
                        if i == 2 {
                            self.sounds.push(UiSound::Back);
                            return vec![UiAction::Closed];
                        }
                        self.sounds.push(UiSound::Click);
                        return vec![UiAction::Dispose { recover: i == 1 }, UiAction::Closed];
                    }
                }
            }
            _ => {}
        }
        vec![]
    }

    pub fn draw(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        draw_console_scrim(out, self.size);
        let (title, empty) = if self.lost.is_some() {
            (tr("ui.sink.title"), tr("ui.sink.empty"))
        } else {
            (tr("ui.disposal.title"), tr("ui.disposal.empty"))
        };
        draw_console_panel(out, self.rect, &title, Some(tokens.func_danger.fg));
        let held = self.held.as_deref().unwrap_or(&empty);
        out.styled_text(
            self.rect.x + PAD,
            self.rect.y + 32.,
            held,
            FONT_BODY,
            if self.held.is_some() {
                FontStyle::Semibold
            } else {
                FontStyle::Regular
            },
            Some((self.rect.w - 2. * PAD).max(40.0)),
            if self.held.is_some() {
                tokens.text_primary
            } else {
                tokens.text_secondary
            },
            Align::Left,
        );
        let n = self.stacks.to_string();
        let recent = if let Some([water, lava]) = self.lost {
            for (i, (label, swatch)) in [
                (
                    tr_args("ui.sink.water", &[("ml", &water.to_string())]),
                    tokens.func_fluid.fg,
                ),
                (
                    tr_args("ui.sink.lava", &[("ml", &lava.to_string())]),
                    tokens.accent_primary.fg,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let row = Rect::new(
                    self.rect.x + PAD,
                    self.rect.y + 78. + 25. * i as f32,
                    self.rect.w - 2. * PAD,
                    23.,
                );
                draw_console_card(out, row, None);
                out.fill(Rect::new(row.x + 6., row.y + 6., 10., 10.), swatch);
                out.icon(
                    Rect::new(row.x + 20., row.y + 5., 12., 12.),
                    IconKind::Fluid,
                    swatch,
                );
                out.styled_text(
                    row.x + 36.,
                    row.y + 4.,
                    label,
                    FONT_CAPTION,
                    FontStyle::MonoNumeric,
                    Some((row.w - 42.).max(40.)),
                    tokens.text_primary,
                    Align::Left,
                );
            }
            tr_args("ui.sink.recent", &[("n", &n)])
        } else {
            tr_args("ui.disposal.recent", &[("n", &n)])
        };
        out.styled_text(
            self.rect.x + PAD,
            self.rect.y + 56.,
            &recent,
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some((self.rect.w - 2. * PAD).max(40.)),
            tokens.text_secondary,
            Align::Left,
        );
        for (i, (r, active, label)) in self.controls().into_iter().enumerate() {
            let (variant, icon) = match i {
                0 => (ButtonVariant::Danger, Some(IconKind::Warn)),
                1 => (ButtonVariant::Secondary, Some(IconKind::Refresh)),
                _ => (ButtonVariant::Ghost, Some(IconKind::Close)),
            };
            draw_console_button(
                out,
                r,
                &tr(label),
                variant,
                icon,
                r.contains(self.pointer.0, self.pointer.1),
                active,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn click(s: &mut Screen, x: f32, y: f32) -> Vec<UiAction> {
        s.event(&UiEvent::Move { x, y });
        s.event(&UiEvent::Press {
            button: Button::Left,
            shift: false,
        })
    }

    #[test]
    fn only_explicit_confirm_or_recover_submits() {
        let mut s = Screen::new((392., 162.), Some("石头 × 3".into()), 2);
        assert!(s.event(&UiEvent::Key(Key::Enter)).is_empty());
        assert_eq!(
            click(&mut s, 90., 99.),
            [UiAction::Dispose { recover: false }, UiAction::Closed]
        );
        assert_eq!(
            click(&mut s, 300., 99.),
            [UiAction::Dispose { recover: true }, UiAction::Closed]
        );
        assert_eq!(click(&mut s, 90., 129.), [UiAction::Closed]);
        assert_eq!(s.event(&UiEvent::Key(Key::Escape)), [UiAction::Closed]);
    }
    #[test]
    fn sink_rows_do_not_trigger_disposal() {
        let mut s = Screen::sink((392., 214.), None, 1, [1000, 0]);
        assert!(click(&mut s, 90., 99.).is_empty());
        assert!(click(&mut s, 90., 150.).is_empty());
        assert_eq!(
            click(&mut s, 310., 150.),
            [UiAction::Dispose { recover: true }, UiAction::Closed]
        );
        let mut s = Screen::sink((392., 214.), Some("水桶".into()), 0, [0, 0]);
        assert_eq!(
            click(&mut s, 90., 150.),
            [UiAction::Dispose { recover: false }, UiAction::Closed]
        );
    }
    #[test]
    fn no_held_item_and_no_records_disable_both_buttons() {
        let mut s = Screen::new((392., 162.), None, 0);
        assert!(click(&mut s, 90., 99.).is_empty());
        assert_eq!(s.take_sounds(), [UiSound::Denied]);
        assert!(click(&mut s, 300., 99.).is_empty());
        assert_eq!(s.take_sounds(), [UiSound::Denied]);
        assert_eq!(click(&mut s, 90., 129.), [UiAction::Closed]);
        assert_eq!(s.take_sounds(), [UiSound::Back]);
    }
}
