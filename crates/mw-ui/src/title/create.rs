//! 新建世界页：分段表单布局、预设分段器、地形 Toggle、玩法包卡片与裁切滚动。
//!
//! 只维护输入状态并产出 [`TitleAction::CreateWorld`]，种子文字怎么变成数字由调用方决定。

use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::PAD;
use crate::title::{PackSelection, TitleAction, WorldProfileKind};
use crate::ui_audio::UiSound;
use crate::widgets::segment_rects;

/// 种子输入框最多容纳的字符数。
const MAX_SEED_CHARS: usize = 64;

impl super::Title {
    /// 新建页只展示宿主提供的包。每次打开时重新选中全部可用包。
    pub fn with_available_packs(mut self, mut available: PackSelection) -> Self {
        available.vault &= available.factory;
        self.create.available = available;
        self.create.reset();
        self
    }
}

pub(super) struct CreatePage {
    pub(super) buf: String,
    pub(super) profile: WorldProfileKind,
    pub(super) flat: bool,
    pub(super) available: PackSelection,
    pub(super) packs: PackSelection,
    pub(super) size: (f32, f32),
    pub(super) pointer: (f32, f32),
    pub(super) focus: Option<usize>,
    pub(super) scroll_px: f32,
    sounds: Vec<UiSound>,
}

impl CreatePage {
    pub(super) fn new(size: (f32, f32)) -> Self {
        Self {
            buf: String::new(),
            profile: WorldProfileKind::Stable,
            flat: false,
            available: PackSelection::default(),
            packs: PackSelection::default(),
            size,
            pointer: (0.0, 0.0),
            focus: None,
            scroll_px: 0.0,
            sounds: Vec::new(),
        }
    }

    pub(super) fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(super) fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
        self.scroll_px = self.scroll_px.clamp(0.0, self.max_scroll());
    }

    /// 打开页面时清空上次输入并重置为稳定世界与默认玩法包。
    pub(super) fn reset(&mut self) {
        self.buf.clear();
        self.profile = WorldProfileKind::Stable;
        self.flat = false;
        self.packs = self.available;
        self.focus = None;
        self.scroll_px = 0.0;
    }

    pub(super) fn panel_rect(&self) -> Rect {
        let max_w = self.size.0.max(120.0);
        let max_h = self.size.1.max(200.0);
        let w = (self.size.0 - 24.0).clamp(240.0, 560.0).min(max_w);
        let ideal_h = self.content_height() + 92.0;
        let h = ideal_h
            .clamp(240.0, (self.size.1 - 24.0).max(200.0))
            .min(max_h);
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    pub(super) fn body_rect(&self) -> Rect {
        let p = self.panel_rect();
        Rect::new(
            p.x + PAD,
            p.y + 38.0,
            (p.w - 2.0 * PAD).max(120.0),
            (p.h - 86.0).max(60.0),
        )
    }

    pub(super) fn content_height(&self) -> f32 {
        let pack_count = self.available.indices().count();
        let pack_rows = if pack_count == 0 {
            0.0
        } else {
            let cols = self.pack_cols();
            pack_count.div_ceil(cols) as f32
        };
        if pack_count == 0 {
            196.0
        } else {
            218.0 + pack_rows * 36.0
        }
    }

    pub(super) fn max_scroll(&self) -> f32 {
        (self.content_height() - self.body_rect().h).max(0.0)
    }

    pub(super) fn pack_cols(&self) -> usize {
        if self.size.0 >= 480.0 {
            3
        } else {
            2
        }
    }

    pub(super) fn field(&self) -> Rect {
        let b = self.body_rect();
        Rect::new(b.x, b.y + 20.0 - self.scroll_px, b.w - 8.0, 28.0)
    }

    pub(super) fn profile_segmented(&self) -> Rect {
        let b = self.body_rect();
        Rect::new(b.x, b.y + 74.0 - self.scroll_px, b.w - 8.0, 28.0)
    }

    pub(super) fn terrain_row(&self) -> Rect {
        let b = self.body_rect();
        Rect::new(b.x, b.y + 114.0 - self.scroll_px, b.w - 8.0, 34.0)
    }

    /// 废城探险的地图是固定的，没有地形可选。
    pub(super) fn can_pick_terrain(&self) -> bool {
        self.profile != WorldProfileKind::Expedition
    }

    fn toggle_terrain(&mut self) {
        if self.can_pick_terrain() {
            self.flat = !self.flat;
            self.sounds.push(UiSound::Toggle(self.flat));
        } else {
            self.sounds.push(UiSound::Denied);
        }
    }

    pub(super) fn pack_button(&self, slot: usize) -> Rect {
        let b = self.body_rect();
        let cols = self.pack_cols();
        let col = (slot % cols) as f32;
        let row = (slot / cols) as f32;
        let gap = 8.0;
        let bw = ((b.w - 8.0 - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        Rect::new(
            b.x + col * (bw + gap),
            b.y + 204.0 + row * 36.0 - self.scroll_px,
            bw,
            30.0,
        )
    }

    pub(super) fn buttons(&self) -> (Rect, Rect) {
        let p = self.panel_rect();
        let y = p.bottom() - PAD - 30.0;
        let back = Rect::new(p.right() - PAD - 92.0, y, 92.0, 30.0);
        let create = Rect::new(back.x - 116.0, y, 108.0, 30.0);
        (create, back)
    }

    fn create(&self) -> Vec<TitleAction> {
        vec![TitleAction::CreateWorld {
            seed_text: self.buf.trim().to_owned(),
            profile: self.profile,
            flat: self.flat && self.can_pick_terrain(),
            packs: self.packs,
        }]
    }

    fn click_profile_index(&mut self, idx: usize) {
        let all = [
            WorldProfileKind::Stable,
            WorldProfileKind::Test,
            WorldProfileKind::Expedition,
        ];
        let picked = all[idx.min(all.len() - 1)];
        self.profile = if picked == self.profile {
            self.profile.next()
        } else {
            picked
        };
        self.sounds.push(UiSound::Tab);
    }

    /// 返回 `(动作, 是否退出本页)`。
    pub(super) fn event(&mut self, ev: &UiEvent) -> (Vec<TitleAction>, bool) {
        let create_idx = 2 + self.available.indices().count();
        let count = create_idx + 2;
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                self.focus = None;
            }
            UiEvent::Scroll(d) => {
                self.scroll_px = (self.scroll_px + d as f32 * 28.0).clamp(0.0, self.max_scroll());
            }
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return (vec![], true);
            }
            UiEvent::Key(Key::Up | Key::Left) => {
                self.focus = Some(self.focus.map_or(create_idx, |i| (i + count - 1) % count));
            }
            UiEvent::Key(Key::Down | Key::Right | Key::Tab) => {
                self.focus = Some(self.focus.map_or(create_idx, |i| (i + 1) % count));
            }
            UiEvent::Key(Key::Enter) => match self.focus {
                Some(0) => {
                    self.profile = self.profile.next();
                    self.sounds.push(UiSound::Tab);
                }
                Some(1) => self.toggle_terrain(),
                Some(i) if i == create_idx + 1 => {
                    self.sounds.push(UiSound::Back);
                    return (vec![], true);
                }
                Some(i) if i < create_idx => {
                    if let Some(index) = self.available.indices().nth(i - 2) {
                        self.packs.toggle(index);
                        self.sounds.push(UiSound::Toggle(self.packs.get(index)));
                    }
                }
                _ => {
                    self.sounds.push(UiSound::Click);
                    return (self.create(), false);
                }
            },
            UiEvent::Key(Key::Backspace) => {
                self.buf.pop();
            }
            UiEvent::Char(c) if !c.is_control() && self.buf.chars().count() < MAX_SEED_CHARS => {
                self.buf.push(c);
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (create, back) = self.buttons();
                let (x, y) = self.pointer;
                if create.contains(x, y) {
                    self.sounds.push(UiSound::Click);
                    return (self.create(), false);
                }
                if back.contains(x, y) {
                    self.sounds.push(UiSound::Back);
                    return (vec![], true);
                }
                if self.body_rect().contains(x, y) {
                    let seg = self.profile_segmented();
                    if seg.contains(x, y) {
                        let rects = segment_rects(seg, 3);
                        let idx = rects
                            .iter()
                            .position(|r| x >= r.x && x < r.right())
                            .unwrap_or(0);
                        self.click_profile_index(idx);
                        return (vec![], false);
                    }
                    if self.terrain_row().contains(x, y) {
                        self.toggle_terrain();
                        return (vec![], false);
                    }
                    for (slot, index) in self.available.indices().enumerate() {
                        if self.pack_button(slot).contains(x, y) {
                            self.packs.toggle(index);
                            self.sounds.push(UiSound::Toggle(self.packs.get(index)));
                            return (vec![], false);
                        }
                    }
                }
            }
            _ => {}
        }
        (vec![], false)
    }
}
