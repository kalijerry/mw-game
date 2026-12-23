//! 配方组方案导入导出轻量模态弹窗状态机：版本化 JSON 编解码、剪贴板粘贴与手柄焦点操作。

use mw_items::bookmark_preset::{PresetError, PresetImportReport, RecipeGroupPreset};
use mw_items::{BookmarkStore, GroupMode, RecipeGroup};

use super::preset_draw::modal_layout;
use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::ui::Data;
use crate::ui_audio::UiSound;

#[derive(Clone, Debug)]
pub(super) enum DialogMode {
    Export {
        name: String,
        count: usize,
        mode: GroupMode,
        json: String,
        copied: bool,
    },
    Import {
        raw: String,
        preview: Option<Result<PresetImportReport, PresetError>>,
    },
}

/// 配方组导入导出模态弹窗状态机。
#[derive(Clone, Debug)]
pub struct PresetDialog {
    pub(super) mode: DialogMode,
    pub(super) pointer: (f32, f32),
    pub(super) focus_btn: usize,
    sounds: Vec<UiSound>,
}

/// 模态弹窗一帧事件的处理结果。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DialogOutcome {
    pub close: bool,
    pub changed: bool,
    pub actions: Vec<UiAction>,
    pub imported_group_id: Option<String>,
}

impl PresetDialog {
    /// 打开指定配方组的导出弹窗。
    pub fn export(group: &RecipeGroup) -> Result<Self, PresetError> {
        let json = RecipeGroupPreset::from_group(group)?.encode_json()?;
        Ok(Self {
            mode: DialogMode::Export {
                name: group.name.clone(),
                count: group.entries.len(),
                mode: group.mode,
                json,
                copied: false,
            },
            pointer: (-1.0, -1.0),
            focus_btn: 0,
            sounds: vec![UiSound::Click],
        })
    }

    /// 打开空白导入弹窗。
    pub fn import() -> Self {
        Self {
            mode: DialogMode::Import {
                raw: String::new(),
                preview: None,
            },
            pointer: (-1.0, -1.0),
            focus_btn: 0,
            sounds: vec![UiSound::Click],
        }
    }

    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub fn exported_json(&self) -> Option<&str> {
        match &self.mode {
            DialogMode::Export { json, .. } => Some(json.as_str()),
            DialogMode::Import { .. } => None,
        }
    }

    pub fn import_preview(&self) -> Option<&Result<PresetImportReport, PresetError>> {
        match &self.mode {
            DialogMode::Import { preview, .. } => preview.as_ref(),
            DialogMode::Export { .. } => None,
        }
    }

    pub fn button_rects(&self, screen: (f32, f32), touch: bool) -> Vec<Rect> {
        modal_layout(screen, self.btn_count(), touch).2
    }

    pub(super) fn btn_count(&self) -> usize {
        if matches!(self.mode, DialogMode::Export { .. }) {
            2
        } else {
            3
        }
    }

    fn refresh(&mut self, data: &Data) {
        if let DialogMode::Import { raw, preview } = &mut self.mode {
            *preview = (!raw.trim().is_empty())
                .then(|| RecipeGroupPreset::import_json(raw, data.items, data.recipes));
        }
    }

    /// 处理弹窗输入事件（含 `UiEvent::Paste`、手柄焦点与按钮点击）。
    pub fn event(
        &mut self,
        screen: (f32, f32),
        touch: bool,
        ev: &UiEvent,
        data: &Data,
        store: &mut BookmarkStore,
    ) -> DialogOutcome {
        let (body, _, buttons) = modal_layout(screen, self.btn_count(), touch);
        match ev {
            UiEvent::Move { x, y } => self.pointer = (*x, *y),
            UiEvent::Paste(text) => {
                if let DialogMode::Import { raw, .. } = &mut self.mode {
                    *raw = text.clone();
                    self.refresh(data);
                    self.sounds.push(UiSound::Click);
                }
            }
            UiEvent::Char(c) if !c.is_control() => {
                if let DialogMode::Import { raw, .. } = &mut self.mode {
                    raw.push(*c);
                    self.refresh(data);
                }
            }
            _ => {}
        }
        if let Some((key, _)) = ev.key_info() {
            match key {
                Key::Escape => {
                    self.sounds.push(UiSound::Back);
                    return DialogOutcome {
                        close: true,
                        ..Default::default()
                    };
                }
                Key::Backspace => {
                    if let DialogMode::Import { raw, .. } = &mut self.mode {
                        raw.pop();
                        self.refresh(data);
                    }
                }
                Key::Left | Key::PrevPage => {
                    let n = self.btn_count();
                    self.focus_btn = (self.focus_btn + n - 1) % n;
                    self.sounds.push(UiSound::Tick);
                }
                Key::Right | Key::NextPage | Key::Tab => {
                    self.focus_btn = (self.focus_btn + 1) % self.btn_count();
                    self.sounds.push(UiSound::Tick);
                }
                Key::Enter => return self.activate(self.focus_btn, store),
                _ => {}
            }
        }
        if let Some((Button::Left, _)) = ev.press_info() {
            let (px, py) = self.pointer;
            if let Some(i) = buttons.iter().position(|r| r.contains(px, py)) {
                self.focus_btn = i;
                return self.activate(i, store);
            }
            if !body.contains(px, py) {
                self.sounds.push(UiSound::Back);
                return DialogOutcome {
                    close: true,
                    ..Default::default()
                };
            }
        }
        DialogOutcome::default()
    }

    fn activate(&mut self, idx: usize, store: &mut BookmarkStore) -> DialogOutcome {
        let mut out = DialogOutcome::default();
        match &mut self.mode {
            DialogMode::Export { json, copied, .. } if idx == 0 => {
                *copied = true;
                self.sounds.push(UiSound::Click);
                out.actions.push(UiAction::CopyClipboard(json.clone()));
            }
            DialogMode::Import { .. } if idx == 0 => {
                self.sounds.push(UiSound::Click);
                out.actions.push(UiAction::RequestPaste);
            }
            DialogMode::Import { preview, .. } if idx == 1 => {
                if let Some(Ok(rep)) = preview.clone() {
                    let id = store.create_group(rep.group.name, rep.group.mode);
                    if let Some(dst) = store.group_mut(&id) {
                        dst.batch_multiplier = rep.group.batch_multiplier;
                        dst.entries = rep.group.entries;
                        dst.collapsed = false;
                        dst.pinned_hud = false;
                    }
                    self.sounds.push(UiSound::Click);
                    out.changed = true;
                    out.close = true;
                    out.imported_group_id = Some(id);
                } else {
                    self.sounds.push(UiSound::Denied);
                }
            }
            _ => {
                self.sounds.push(UiSound::Back);
                out.close = true;
            }
        }
        out
    }
}
