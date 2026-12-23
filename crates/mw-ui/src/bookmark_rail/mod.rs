//! 左侧常驻收藏栏（`BookmarkRail`）：状态机、撤销栈与对外接口。

mod actions;
mod badge;
pub(crate) mod craft_btn;
pub(crate) mod craft_tip;
mod draw;
mod draw_rows;
mod events;
pub(crate) mod layout;
pub mod preset_dialog;
mod preset_draw;
mod reorder;
mod tip;

pub use badge::{entry_badge, group_badge};
pub(crate) use draw::truncate as truncate_text;
pub use preset_dialog::PresetDialog;

use mw_items::craft_plan::ChainModeKind;
use mw_items::{BookmarkStore, GroupMode, RecipeGroup, MAX_BATCH_MULTIPLIER, MIN_BATCH_MULTIPLIER};

use crate::action::UiAction;
use crate::hud_tracker::MAX_PINNED_HUD_GROUPS;
use crate::input::{clamp_dt, Modifiers};
use crate::ui_audio::UiSound;

/// 删除配方组后的逻辑撤销窗口时长（秒），仅随帧 `dt` 推进。
pub const UNDO_DURATION_SECS: f32 = 5.0;
/// 连锁合成状态/拒绝横幅的逻辑显示时长（秒）。
pub const NOTICE_DURATION_SECS: f32 = 4.0;

/// 收藏条目与配方组的三态现料可做徽章。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CraftabilityBadge {
    /// `✓`（绿色）：当前库存池可直接单步合成。
    Craftable,
    /// `⛓`（青色）：原料足够经连锁合成做出。
    ChainCraftable,
    /// `N/M`（琥珀/红）：尚缺原料。
    Missing { have: u32, need: u32 },
}

/// 删除整个配方组后的可撤销快照。
#[derive(Clone, Debug, PartialEq)]
pub struct UndoDeletedGroup {
    pub group: RecipeGroup,
    pub index: usize,
    pub remaining_secs: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DragState {
    pub from_group: String,
    pub from_idx: usize,
    pub start_y: f32,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RailLookup {
    Item {
        key: String,
        uses: bool,
    },
    SavedRecipe {
        recipe_id: String,
        output_key: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RailChainTrigger {
    Group {
        group_id: String,
        mode: ChainModeKind,
    },
    Entry {
        group_id: String,
        entry_idx: usize,
        mode: ChainModeKind,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RailOutcome {
    pub consumed: bool,
    pub changed: bool,
    pub lookup: Option<RailLookup>,
    pub chain_craft: Option<RailChainTrigger>,
    pub actions: Vec<UiAction>,
}

/// 左侧常驻收藏栏状态机。
#[derive(Debug, Default)]
pub struct BookmarkRail {
    pub(crate) active_group: Option<String>,
    pub(crate) selected: Option<(String, usize)>,
    pub(crate) scroll: f32,
    pub(crate) drawer_open: bool,
    pub(crate) dragging: Option<DragState>,
    pub(crate) undo: Option<UndoDeletedGroup>,
    pub(crate) pointer: (f32, f32),
    pub(crate) shift_held: bool,
    pub(crate) notice: Option<(String, f32)>,
    pub(crate) preset: Option<PresetDialog>,
    pub(crate) focused_hit: Option<layout::RailHit>,
    sounds: Vec<UiSound>,
}

impl BookmarkRail {
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }
    pub(crate) fn push_sound(&mut self, sound: UiSound) {
        self.sounds.push(sound);
    }
    /// 读取当前连锁合成拒绝/状态横幅文案。
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_ref().map(|(s, _)| s.as_str())
    }
    /// 设置一条限时显示的连锁合成状态或拒绝原因横幅。
    pub fn set_notice(&mut self, msg: String) {
        self.notice = Some((msg, NOTICE_DURATION_SECS));
    }
    /// 显式设置 `Shift` 修饰键状态（用于悬停 BOM 缺口对比与无头测试）。
    pub fn set_shift_held(&mut self, held: bool) {
        self.shift_held = held;
    }
    pub fn drawer_open(&self) -> bool {
        self.drawer_open
    }
    pub fn set_drawer_open(&mut self, open: bool) {
        self.drawer_open = open;
    }
    pub fn pending_undo(&self) -> Option<&UndoDeletedGroup> {
        self.undo.as_ref()
    }
    /// 按帧逻辑步长 `dt`（夹紧至 `0.0..=0.1`）推进撤销条与提示横幅倒计时，不依赖墙钟。
    pub fn tick(&mut self, dt: f32) {
        let dt = clamp_dt(dt);
        if let Some(undo) = &mut self.undo {
            undo.remaining_secs -= dt;
            if undo.remaining_secs <= 0.0 {
                self.undo = None;
            }
        }
        if let Some((_, left)) = &mut self.notice {
            *left -= dt;
            if *left <= 0.0 {
                self.notice = None;
            }
        }
    }
    pub fn active_group_id<'a>(&'a self, store: &'a BookmarkStore) -> Option<&'a str> {
        store
            .group(self.active_group.as_deref()?)
            .map(|g| g.id.as_str())
    }
    /// 删除指定配方组并压入 5 秒逻辑倒计时的撤销条。
    pub fn delete_group(&mut self, store: &mut BookmarkStore, group_id: &str) -> bool {
        let Some(index) = store.groups.iter().position(|g| g.id == group_id) else {
            return false;
        };
        let group = store.groups.remove(index);
        if self.active_group.as_deref() == Some(group_id) {
            self.active_group = store.groups.first().map(|g| g.id.clone());
        }
        if self
            .selected
            .as_ref()
            .is_some_and(|(gid, _)| gid == group_id)
        {
            self.selected = None;
        }
        self.undo = Some(UndoDeletedGroup {
            group,
            index,
            remaining_secs: UNDO_DURATION_SECS,
        });
        self.push_sound(UiSound::Back);
        true
    }
    /// 撤销最近一次分组删除，完整恢复原分组内容与顺序。
    pub fn undo_delete(&mut self, store: &mut BookmarkStore) -> bool {
        let Some(undo) = self.undo.take() else {
            return false;
        };
        let at = undo.index.min(store.groups.len());
        self.active_group = Some(undo.group.id.clone());
        store.groups.insert(at, undo.group);
        self.push_sound(UiSound::Click);
        true
    }
    pub fn total_entries(store: &BookmarkStore) -> usize {
        store.groups.iter().map(|g| g.entries.len()).sum()
    }
    pub(crate) fn toggle_group_mode(&mut self, store: &mut BookmarkStore, group_id: &str) -> bool {
        let Some(group) = store.group_mut(group_id) else {
            return false;
        };
        group.mode = match group.mode {
            GroupMode::ListMode => GroupMode::ChainMode,
            GroupMode::ChainMode => {
                group.pinned_hud = false;
                GroupMode::ListMode
            }
        };
        self.push_sound(UiSound::Tab);
        true
    }
    /// 切换指定 `ChainMode` 配方组的 HUD 备料追踪钉选状态（最多保留 2 组）。
    pub fn toggle_pin_hud(&mut self, store: &mut BookmarkStore, group_id: &str) -> bool {
        let Some(idx) = store.groups.iter().position(|g| g.id == group_id) else {
            self.push_sound(UiSound::Denied);
            return false;
        };
        if store.groups[idx].mode != GroupMode::ChainMode {
            self.push_sound(UiSound::Denied);
            return false;
        }
        let next = !store.groups[idx].pinned_hud;
        if next {
            let mut pinned: Vec<usize> = store
                .groups
                .iter()
                .enumerate()
                .filter(|(i, g)| *i != idx && g.pinned_hud && g.mode == GroupMode::ChainMode)
                .map(|(i, _)| i)
                .collect();
            while pinned.len() >= MAX_PINNED_HUD_GROUPS {
                store.groups[pinned.remove(0)].pinned_hud = false;
            }
        }
        store.groups[idx].pinned_hud = next;
        self.active_group = Some(group_id.to_owned());
        self.push_sound(UiSound::Toggle(next));
        true
    }
    /// 配方组导入/导出弹窗是否处于打开状态。
    pub fn preset_dialog_open(&self) -> bool {
        self.preset.is_some()
    }
    /// 只读访问当前打开的导入/导出弹窗（供测试检查预览与告警状态）。
    pub fn preset_dialog(&self) -> Option<&PresetDialog> {
        self.preset.as_ref()
    }
    /// 打开指定配方组的方案导出弹窗。
    pub fn open_export(&mut self, store: &BookmarkStore, group_id: &str) -> bool {
        let Some(group) = store.group(group_id) else {
            self.push_sound(UiSound::Denied);
            return false;
        };
        match PresetDialog::export(group) {
            Ok(dlg) => {
                self.preset = Some(dlg);
                self.push_sound(UiSound::Click);
                true
            }
            Err(_) => {
                self.push_sound(UiSound::Denied);
                false
            }
        }
    }
    /// 打开配方组方案导入弹窗。
    pub fn open_import(&mut self) {
        self.preset = Some(PresetDialog::import());
        self.push_sound(UiSound::Click);
    }
}

/// 按修饰键缩放数量：`step > 0` 增加，`step < 0` 减少；`Shift` 为 `±8`，`Ctrl` 为 `×10`/`÷10`。
pub fn scale_count(current: u32, step: i32, mods: Modifiers) -> u32 {
    if step == 0 {
        return current.clamp(MIN_BATCH_MULTIPLIER, MAX_BATCH_MULTIPLIER);
    }
    let next = if mods.ctrl {
        if step > 0 {
            current.saturating_mul(10)
        } else {
            (current / 10).max(MIN_BATCH_MULTIPLIER)
        }
    } else {
        let mag: u32 = if mods.shift { 8 } else { 1 };
        if step > 0 {
            current.saturating_add(mag)
        } else {
            current.saturating_sub(mag)
        }
    };
    next.clamp(MIN_BATCH_MULTIPLIER, MAX_BATCH_MULTIPLIER)
}
