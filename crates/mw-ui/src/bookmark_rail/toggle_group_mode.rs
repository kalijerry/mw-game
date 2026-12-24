//! 从 `bookmark_rail` 拆出：`toggle_group_mode`、`toggle_pin_hud`、`preset_dialog_open` 等。

use super::*;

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

impl BookmarkRail {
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
