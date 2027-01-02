//! 新建世界页：分段表单布局、预设分段器、地形 Toggle、玩法包卡片与裁切滚动。
//!
//! 只维护输入状态并产出 [`TitleAction::CreateWorld`]，种子文字怎么变成数字由调用方决定。

use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::PAD;
use crate::title::{EditionChoice, PackSelection, TitleAction, WorldProfileKind};
use crate::ui_audio::UiSound;
use crate::widgets::segment_rects;
mod event;

/// 种子输入框最多容纳的字符数。
const MAX_SEED_CHARS: usize = 64;

impl super::Title {
    /// 新建页只展示宿主提供的包。每次打开时重新选中默认可用包，海战包保持按需启用。
    pub fn with_available_packs(mut self, mut available: PackSelection) -> Self {
        available.vault &= available.factory;
        available.naval &= available.factory;
        self.create.available = available;
        self.create.reset();
        self
    }
}

pub(super) struct CreatePage {
    pub(super) buf: String,
    pub(super) profile: WorldProfileKind,
    pub(super) creative: bool,
    pub(super) flat: bool,
    pub(super) edition: EditionChoice,
    pub(super) gamerules: super::GameruleSelection,
    pub(super) rules_modal: super::create_rules::RulesModal,
    pub(super) world_options: super::WorldOptionsSelection,
    pub(super) options_modal: super::create_options::OptionsModal,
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
            creative: false,
            flat: false,
            edition: EditionChoice::Full,
            gamerules: super::GameruleSelection::default(),
            rules_modal: super::create_rules::RulesModal::default(),
            world_options: super::WorldOptionsSelection::default(),
            options_modal: super::create_options::OptionsModal::default(),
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

    /// 打开页面时清空上次输入并重置为生存模式、稳定世界与默认玩法包。
    pub(super) fn reset(&mut self) {
        self.buf.clear();
        self.profile = WorldProfileKind::Stable;
        (self.creative, self.flat) = (false, false);
        self.edition = EditionChoice::Full;
        self.gamerules = Default::default();
        self.rules_modal.reset();
        self.world_options = Default::default();
        self.options_modal.reset();
        (self.packs, self.focus, self.scroll_px) = (self.available, None, 0.0);
        self.packs.naval = false;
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
            202.0
        } else {
            220.0 + pack_rows * 34.0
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

    /// 版本和游戏模式并排占一行，版本在左。
    fn choice_half(&self, right: bool) -> Rect {
        let b = self.body_rect();
        let w = ((b.w - 16.0) / 2.0).floor();
        let x = b.x + if right { w + 8.0 } else { 0.0 };
        Rect::new(x, b.y + 64.0 - self.scroll_px, w, 26.0)
    }

    pub(super) fn edition_segmented(&self) -> Rect {
        self.choice_half(false)
    }

    /// 轻量版和空岛版要靠工厂内容，本端没编进工厂时只能选完整版；选上时连同工厂一起打开。
    fn click_edition_index(&mut self, idx: usize) {
        let edition = EditionChoice::ALL[idx.min(EditionChoice::ALL.len() - 1)];
        if edition == self.edition {
            return;
        }
        let needs_factory = edition != EditionChoice::Full;
        if needs_factory && !self.available.factory {
            self.sounds.push(UiSound::Denied);
            return;
        }
        self.edition = edition;
        self.packs.factory |= needs_factory;
        self.sounds.push(UiSound::Tab);
    }

    /// 开关一个玩法包；关掉工厂时版本退回完整版。
    fn toggle_pack(&mut self, index: usize) {
        self.packs.toggle(index);
        if !self.packs.factory {
            self.edition = EditionChoice::Full;
        }
        self.sounds.push(UiSound::Toggle(self.packs.get(index)));
    }

    pub(super) fn field(&self) -> Rect {
        let b = self.body_rect();
        Rect::new(b.x, b.y + 16.0 - self.scroll_px, b.w - 8.0, 26.0)
    }

    pub(super) fn mode_segmented(&self) -> Rect {
        self.choice_half(true)
    }

    pub(super) fn profile_segmented(&self) -> Rect {
        let b = self.body_rect();
        Rect::new(b.x, b.y + 112.0 - self.scroll_px, b.w - 8.0, 26.0)
    }

    pub(super) fn terrain_row(&self) -> Rect {
        let b = self.body_rect();
        Rect::new(b.x, b.y + 144.0 - self.scroll_px, b.w - 8.0, 30.0)
    }

    /// 废城探险的地图是固定的，没有地形可选。
    pub(super) fn can_pick_terrain(&self) -> bool {
        self.profile != WorldProfileKind::Expedition
    }

    fn toggle_terrain(&mut self) {
        if self.options_modal.has_landscapes(&self.world_options) {
            self.options_modal.open = true;
            self.sounds.push(UiSound::Click);
        } else if self.can_pick_terrain() {
            self.flat = !self.flat;
            self.world_options.preset = if self.flat {
                super::WorldPresetChoice::Flat
            } else {
                super::WorldPresetChoice::Standard
            };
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
            b.y + 220.0 + row * 34.0 - self.scroll_px,
            bw,
            28.0,
        )
    }

    pub(super) fn buttons(&self) -> (Rect, Rect) {
        let p = self.panel_rect();
        let y = p.bottom() - PAD - 30.0;
        let back = Rect::new(p.right() - PAD - 92.0, y, 92.0, 30.0);
        (Rect::new(back.x - 116.0, y, 108.0, 30.0), back)
    }

    fn create(&mut self) -> Vec<TitleAction> {
        if self.landscape_problem().is_some() {
            self.sounds.push(UiSound::Denied);
            return vec![];
        }
        self.sounds.push(UiSound::Click);
        let mut opts = self.world_options.clone();
        if !self.can_pick_terrain() && opts.preset == super::WorldPresetChoice::Flat {
            opts.preset = super::WorldPresetChoice::Standard;
        }
        vec![TitleAction::CreateWorld {
            seed_text: self.buf.trim().to_owned(),
            profile: self.profile,
            creative: self.creative && !opts.hardcore,
            flat: self.flat && self.can_pick_terrain(),
            packs: self.packs,
            edition: self.edition,
            gamerules: self.gamerules,
            world_options: opts,
        }]
    }

    pub(super) fn click_mode_index(&mut self, idx: usize) {
        let picked = idx > 0;
        if self.world_options.hardcore && picked {
            self.sounds.push(UiSound::Denied);
            return;
        }
        if picked != self.creative {
            self.creative = picked;
            self.world_options.mode = if picked {
                super::CreateModeChoice::Creative
            } else {
                super::CreateModeChoice::Survival
            };
            self.sounds.push(UiSound::Tab);
        }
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
}
