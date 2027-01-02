//! 功能试玩页：双列/单列响应式卡片布局与焦点导航；绘制实现见 `trials_draw.rs`。

use super::{Title, TitleAction};
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::PAD;
use crate::tokens::Breakpoint;
use crate::ui_audio::UiSound;

/// 试玩页里的一类场景，宿主用 `Title::with_trials` 交给标题菜单。
pub struct TrialGroup {
    pub id: &'static str,
    /// 场景标识，按显示顺序。
    pub trials: Vec<&'static str>,
}

const CARD_H: f32 = 64.0;
const GAP: f32 = 8.0;

impl Title {
    /// 附带分好类的功能试玩场景，左下角随之出现入口。
    pub fn with_trials(mut self, groups: Vec<TrialGroup>) -> Self {
        self.trials.set_groups(groups);
        self
    }
}

pub(super) struct TrialsPage {
    pub(super) size: (f32, f32),
    pub(super) pointer: (f32, f32),
    pub(super) groups: Vec<TrialGroup>,
    open: Option<usize>,
    pub(super) scroll_row: usize,
    pub(super) focus: usize,
    sounds: Vec<UiSound>,
}

impl TrialsPage {
    pub(super) fn new(size: (f32, f32)) -> Self {
        Self {
            size,
            pointer: (0.0, 0.0),
            groups: Vec::new(),
            open: None,
            scroll_row: 0,
            focus: 0,
            sounds: Vec::new(),
        }
    }

    pub(super) fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(super) fn set_groups(&mut self, groups: Vec<TrialGroup>) {
        self.groups = groups;
        self.reset();
    }

    pub(super) fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    pub(super) fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
        self.follow();
    }

    pub(super) fn reset(&mut self) {
        self.open = None;
        (self.scroll_row, self.focus) = (0, 0);
    }

    pub(super) fn opened(&self) -> Option<&TrialGroup> {
        self.open.map(|i| &self.groups[i])
    }

    pub(super) fn len(&self) -> usize {
        self.opened().map_or(self.groups.len(), |g| g.trials.len())
    }

    fn cols(&self) -> usize {
        if Breakpoint::from_size(self.size.0, self.size.1) == Breakpoint::Compact
            || self.panel_rect().w < 460.0
        {
            1
        } else {
            2
        }
    }

    pub(super) fn total_rows(&self) -> usize {
        self.len().div_ceil(self.cols())
    }

    pub(super) fn panel_rect(&self) -> Rect {
        let max_w = self.size.0.max(120.0);
        let max_h = self.size.1.max(200.0);
        let w = (self.size.0 - 20.0).clamp(240.0, 680.0).min(max_w);
        let h = (self.size.1 - 20.0).clamp(220.0, 480.0).min(max_h);
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    pub(super) fn viewport(&self) -> Rect {
        let p = self.panel_rect();
        Rect::new(
            p.x + PAD,
            p.y + 40.0,
            (p.w - 2.0 * PAD).max(120.0),
            (p.h - 90.0).max(70.0),
        )
    }

    pub(super) fn back_rect(&self) -> Rect {
        let p = self.panel_rect();
        Rect::new(p.right() - PAD - 92.0, p.bottom() - PAD - 30.0, 92.0, 30.0)
    }

    pub(super) fn visible_rows(&self) -> usize {
        ((self.viewport().h + GAP) / (CARD_H + GAP))
            .floor()
            .max(1.0) as usize
    }

    pub(super) fn card_rect(&self, index: usize) -> Option<Rect> {
        let cols = self.cols();
        let row = index / cols;
        let col = index % cols;
        let vis = row.checked_sub(self.scroll_row)?;
        if vis >= self.visible_rows() {
            return None;
        }
        let vp = self.viewport();
        let bar = if self.total_rows() > self.visible_rows() {
            10.0
        } else {
            0.0
        };
        let cw = ((vp.w - bar - GAP * (cols as f32 - 1.0)) / cols as f32)
            .floor()
            .max(100.0);
        Some(Rect::new(
            vp.x + col as f32 * (cw + GAP),
            vp.y + vis as f32 * (CARD_H + GAP),
            cw,
            CARD_H,
        ))
    }

    fn follow(&mut self) {
        let cols = self.cols();
        let row = self.focus / cols;
        let vis = self.visible_rows();
        let last = self.total_rows().saturating_sub(vis);
        self.scroll_row = self
            .scroll_row
            .clamp((row + 1).saturating_sub(vis), row)
            .min(last);
    }

    fn hit(&self) -> Option<usize> {
        (0..self.len()).find(|&i| {
            self.card_rect(i)
                .is_some_and(|r| r.contains(self.pointer.0, self.pointer.1))
        })
    }

    fn choose(&mut self, i: usize) -> Vec<TitleAction> {
        let Some(group) = self.opened() else {
            if i < self.groups.len() {
                self.open = Some(i);
                (self.scroll_row, self.focus) = (0, 0);
                self.sounds.push(UiSound::Click);
            }
            return vec![];
        };
        if let Some(&id) = group.trials.get(i) {
            self.sounds.push(UiSound::Click);
            return vec![TitleAction::OpenTrial { id }];
        }
        vec![]
    }

    fn back(&mut self) -> bool {
        self.sounds.push(UiSound::Back);
        let Some(group) = self.open.take() else {
            return true;
        };
        (self.scroll_row, self.focus) = (0, group);
        self.follow();
        false
    }

    pub(super) fn event(&mut self, ev: &UiEvent) -> (Vec<TitleAction>, bool) {
        let last = self.len().saturating_sub(1);
        let cols = self.cols();
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                if let Some(i) = self.hit() {
                    self.focus = i;
                }
            }
            UiEvent::Scroll(d) => {
                let max = self.total_rows().saturating_sub(self.visible_rows()) as i64;
                self.scroll_row = (self.scroll_row as i64 + i64::from(d)).clamp(0, max) as usize;
            }
            UiEvent::Key(Key::Up) => {
                self.focus = self.focus.saturating_sub(cols);
                self.follow();
            }
            UiEvent::Key(Key::Down) => {
                self.focus = (self.focus + cols).min(last);
                self.follow();
            }
            UiEvent::Key(Key::Left) => {
                self.focus = self.focus.saturating_sub(1);
                self.follow();
            }
            UiEvent::Key(Key::Right | Key::Tab) => {
                self.focus = (self.focus + 1).min(last);
                self.follow();
            }
            UiEvent::Key(Key::Enter) => return (self.choose(self.focus), false),
            UiEvent::Key(Key::Escape) => return (vec![], self.back()),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                if let Some(i) = self.hit() {
                    return (self.choose(i), false);
                }
                if self.back_rect().contains(self.pointer.0, self.pointer.1) {
                    return (vec![], self.back());
                }
            }
            _ => {}
        }
        (vec![], false)
    }
}
