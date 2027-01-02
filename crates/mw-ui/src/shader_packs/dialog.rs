//! 授权框的几何和操作。默认焦点在“不允许”；关闭和 Esc 不回传任何决定。

use super::body::{self, Line};
use super::layout::{max_scroll, place, split};
use super::{consent, GrantScope, PackIntent, PageOutcome, ShaderPackPage, ShaderPackView};
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::PAD;
use crate::ui_audio::UiSound;

const WIDTH: f32 = 665.0;
const HEIGHT: f32 = 548.0;
/// 面板窄于这个宽度时三个按钮竖排。
const STACK: f32 = 460.0;

/// 授权框上的按钮。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice {
    Deny,
    Session,
    Remember,
    /// 预检没通过时只有这一个。
    Close,
}

pub(super) struct DialogLayout {
    pub(super) panel: Rect,
    pub(super) title: String,
    pub(super) body: Rect,
    pub(super) lines: Vec<Line>,
    pub(super) placed: Vec<(usize, Rect)>,
    /// 按钮、位置和文字键。
    pub(super) buttons: Vec<(Choice, Rect, &'static str)>,
}

impl ShaderPackPage {
    pub(super) fn dialog_layout(
        &self,
        size: (f32, f32),
        view: &ShaderPackView,
    ) -> Option<DialogLayout> {
        let d = self.dialog.as_ref()?;
        let pack = view.packs.iter().find(|p| p.key == d.pack)?;
        let library = view.library(&d.pack, &d.library)?;
        let w = WIDTH.min((size.0 - 12.0).max(240.0));
        let h = HEIGHT.min((size.1 - 12.0).max(200.0));
        let panel = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        let mut choices: Vec<(Choice, &'static str)> = if library.allowable() {
            let deny = if library.required() {
                "shaderpack.choice.deny"
            } else {
                "shaderpack.choice.deny_basic"
            };
            vec![
                (Choice::Deny, deny),
                (Choice::Session, "shaderpack.choice.session"),
                (Choice::Remember, "shaderpack.choice.remember"),
            ]
        } else {
            vec![(Choice::Close, "shaderpack.choice.close")]
        };
        if self
            .editor
            .forms
            .get(&d.pack)
            .is_some_and(|f| f.session_only)
        {
            choices.retain(|(c, _)| *c != Choice::Remember);
        }
        let inner = Rect::new(panel.x + PAD, panel.y, w - 2.0 * PAD, h);
        let stacked = w < STACK;
        let foot_h = if stacked {
            choices.len() as f32 * 28.0
        } else {
            30.0
        };
        let foot = Rect::new(inner.x, panel.bottom() - foot_h - 8.0, inner.w, foot_h);
        let rects: Vec<Rect> = if stacked {
            (0..choices.len())
                .map(|i| Rect::new(foot.x, foot.y + i as f32 * 28.0, foot.w, 24.0))
                .collect()
        } else {
            split(foot, choices.len()).collect()
        };
        let buttons = choices
            .into_iter()
            .zip(rects)
            .map(|((c, key), r)| (c, r, key))
            .collect();
        let body_r = Rect::new(
            inner.x,
            panel.y + 34.0,
            inner.w,
            (foot.y - panel.y - 40.0).max(0.0),
        );
        let lines = body::wrap(consent::body(pack, library), body_r.w);
        let first = d.scroll.min(max_scroll(&lines, body_r));
        let placed = place(&lines, body_r, first);
        Some(DialogLayout {
            panel,
            title: crate::i18n::tr_args(
                "shaderpack.consent.title",
                &[("pack", &pack.name), ("file", library.id())],
            ),
            body: body_r,
            lines,
            placed,
            buttons,
        })
    }

    pub(super) fn dialog_event(
        &mut self,
        size: (f32, f32),
        pointer: (f32, f32),
        ev: &UiEvent,
        view: &ShaderPackView,
    ) -> PageOutcome {
        let Some(g) = self.dialog_layout(size, view) else {
            self.dialog = None;
            return PageOutcome::None;
        };
        let max = max_scroll(&g.lines, g.body);
        let count = g.buttons.len();
        let Some(d) = self.dialog.as_mut() else {
            return PageOutcome::None;
        };
        d.scroll = d.scroll.min(max);
        let same_spot = d
            .opened_at
            .is_some_and(|(x, y)| (x - pointer.0).abs() < 6.0 && (y - pointer.1).abs() < 6.0);
        let choice = match *ev {
            UiEvent::Key(Key::Escape) => Some(Choice::Close),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => g
                .buttons
                .iter()
                .find(|(_, r, _)| r.contains(pointer.0, pointer.1))
                .map(|b| b.0)
                .filter(|c| !(same_spot && matches!(c, Choice::Session | Choice::Remember))),
            UiEvent::Key(Key::Left) => {
                d.focus = (d.focus + count - 1) % count;
                None
            }
            UiEvent::Key(Key::Right | Key::Tab) => {
                d.focus = (d.focus + 1) % count;
                None
            }
            UiEvent::Key(Key::Enter) => g.buttons.get(d.focus).map(|b| b.0),
            UiEvent::Key(Key::Up) => {
                d.scroll = d.scroll.saturating_sub(1);
                None
            }
            UiEvent::Key(Key::Down) => {
                d.scroll = (d.scroll + 1).min(max);
                None
            }
            UiEvent::Scroll(delta) => {
                let at = d.scroll as i32 + delta.signum() * 3;
                d.scroll = at.clamp(0, max as i32) as usize;
                None
            }
            _ => None,
        };
        match choice {
            Some(choice) => self.decide(choice),
            None => PageOutcome::None,
        }
    }

    fn decide(&mut self, choice: Choice) -> PageOutcome {
        let Some(d) = self.dialog.take() else {
            return PageOutcome::None;
        };
        let scope = match choice {
            Choice::Close => {
                self.sounds.push(UiSound::Back);
                return PageOutcome::None;
            }
            Choice::Deny => {
                self.sounds.push(UiSound::Click);
                return PageOutcome::Intent(PackIntent::Deny {
                    use_basic: matches!(d.after, Some(super::AfterGrant::Use)),
                    pack: d.pack,
                    library: d.library,
                });
            }
            Choice::Session => GrantScope::Session,
            Choice::Remember => GrantScope::Remember,
        };
        self.sounds.push(UiSound::Click);
        PageOutcome::Intent(PackIntent::Grant {
            pack: d.pack,
            library: d.library,
            digest: d.digest,
            scope,
            after: d.after,
        })
    }
}
