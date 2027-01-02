//! 光影参数的显示契约。宿主校验数值、管理草稿并在切图成功后回传实际值。

use super::body::{Block, Button, Tone};
use super::{Dialog, PackIntent, PageOutcome, ShaderPackPage, ShaderPackView, Target};
use crate::i18n::tr;
use std::collections::BTreeMap;

/// 宿主生成的字段。步号从零开始，界面不解析配置文本。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parameter {
    pub id: String,
    pub label: String,
    pub display: String,
    pub tick: u16,
    pub last: u16,
    /// 离散选项。宽度足够时平铺，窄屏保留步进。
    pub choices: Vec<String>,
    pub toggle: bool,
    pub enabled: bool,
    pub hint: String,
}

/// 一组有序参数，组内按作者描述的顺序呈现。
#[derive(Clone, Debug)]
pub struct ParameterGroup {
    pub label: String,
    pub fields: Vec<Parameter>,
}

/// 随包的分组和保存状态。
#[derive(Clone, Debug, Default)]
pub struct PackForm {
    pub groups: Vec<ParameterGroup>,
    pub dirty: bool,
    pub session_only: bool,
}

/// 不含授权信息的本地操作。导入只改变参数草稿。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigAction {
    Set { field: String, tick: u16 },
    Save,
    Undo,
    Reset,
    Export,
    Import,
    Guide,
    Example,
}

/// 仅在通过授权的同一次交互里继续原请求。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AfterGrant {
    Use,
    Set { field: String, tick: u16 },
}

/// 宿主处理操作后的完整快照。review 只由玩家主动请求的操作触发。
#[derive(Debug)]
pub struct EditorUpdate {
    pub view: ShaderPackView,
    pub selected: String,
    pub forms: BTreeMap<String, PackForm>,
    pub message: String,
    pub focus: Option<String>,
    pub review: Option<(String, String, AfterGrant)>,
}

#[derive(Debug, Default)]
pub(super) struct Editor {
    pub(super) selected: Option<String>,
    pub(super) group: usize,
    pub(super) forms: BTreeMap<String, PackForm>,
    pub(super) pressed: Option<(String, crate::draw::Rect, u16)>,
    pub(super) pointer: Option<(f32, f32)>,
}

impl ShaderPackPage {
    pub(crate) fn update(&mut self, update: EditorUpdate) {
        self.set_view(update.view);
        self.editor.selected = Some(update.selected);
        self.editor.forms = update.forms;
        self.note = update.message;
        if let Some(key) = update.focus {
            self.looking = Some(key);
            self.detail = true;
            self.editor.group = 0;
            self.body_scroll = 0;
        }
        if let Some((pack, library, action)) = update.review {
            if let Some(l) = self.host.as_ref().and_then(|v| v.library(&pack, &library)) {
                self.dialog = Some(Dialog {
                    pack,
                    library,
                    digest: l.digest.clone(),
                    focus: 0,
                    scroll: 0,
                    opened_at: self.editor.pointer,
                    after: Some(action),
                });
            }
        }
    }

    pub(super) fn selected<'a>(&'a self, s: &'a crate::settings::Settings) -> &'a str {
        self.editor.selected.as_deref().unwrap_or(&s.shader_pack)
    }

    pub(super) fn config(&self, pack: String, action: ConfigAction) -> PageOutcome {
        PageOutcome::Intent(PackIntent::Configure { pack, action })
    }

    pub(super) fn parameters(&self, pack: &str, width: f32, inline: bool, out: &mut Vec<Block>) {
        let Some(form) = self.editor.forms.get(pack) else {
            return;
        };
        if form.groups.is_empty() {
            return;
        }
        let columns = if width < 355.0 { 2 } else { 3 };
        let group = self.editor.group.min(form.groups.len() - 1);
        if inline {
            let groups: Vec<_> = form
                .groups
                .iter()
                .enumerate()
                .map(|(i, g)| Button {
                    target: Target::Group(i),
                    label: g.label.clone(),
                    enabled: true,
                })
                .collect();
            for row in groups.chunks(columns) {
                out.push(Block::Buttons(row.to_vec()));
            }
        }
        for f in &form.groups[group].fields {
            out.push(Block::Field(f.clone()));
            if !f.hint.is_empty() {
                out.push(Block::Text(f.hint.clone(), Tone::Muted));
            }
        }
    }

    pub(super) fn tools(&self, pack: &str, width: f32, out: &mut Vec<Block>) {
        use ConfigAction::*;
        let Some(form) = self.editor.forms.get(pack) else {
            return;
        };
        let dirty = form.dirty;
        if !form.groups.is_empty() {
            let row = [
                (Save, "save", dirty),
                (Undo, "undo", dirty),
                (Reset, "reset", true),
                (Import, "import", true),
                (Export, "export", true),
            ];
            for part in row.chunks(if width < 385.0 { 3 } else { 5 }) {
                out.push(Block::Buttons(
                    part.iter()
                        .map(|(a, k, enabled)| Button {
                            target: Target::Config(a.clone()),
                            label: tr(&format!("shaderpack.config.{k}")),
                            enabled: *enabled,
                        })
                        .collect(),
                ));
            }
        }
    }
}

pub(super) fn guide(out: &mut Vec<Block>) {
    out.push(Block::Buttons(vec![
        Button {
            target: Target::Config(ConfigAction::Guide),
            label: tr("shaderpack.config.guide"),
            enabled: true,
        },
        Button {
            target: Target::Config(ConfigAction::Example),
            label: tr("shaderpack.config.example"),
            enabled: true,
        },
    ]));
}
