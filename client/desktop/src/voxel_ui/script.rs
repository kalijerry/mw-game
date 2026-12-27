//! 筛选代码窗口逻辑：给管线入口或分拣管的一个出口写 `accept(item)`。
//!
//! 视图层见 `script/view.rs`（采用「暮锻曜仪」工控模态外框与首批匹配物品预览行，
//! 彻底移除裸 `egui::Window`）。

mod budget;
mod editor;
mod view;

use super::machine::{MachineCmd, KIND_CONFIGURE};
use super::VoxelUi;
use mw_items::{ItemId, ItemRegistry};
use mw_play::{filter_item, list_item, rule_item, select_rule, SCRIPT_PREFIX};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::UiAction;
use mw_world::BlockPos;

/// 新脚本的起始内容。
const TEMPLATE: &str = "function accept(item)\n    return item.name:find(\"锭\") ~= nil\nend\n";
/// 脚本字节上限，与沙盒一致。
pub(super) const MAX_SOURCE: usize = 4096;
const PREVIEW_LIMIT: usize = 12;

#[derive(Default)]
pub(super) struct Panel {
    /// 正在编辑的格子和出口（`None` 是入口）。
    pub(super) target: Option<(BlockPos, Option<u8>)>,
    pub(super) text: String,
    limit: std::sync::OnceLock<usize>,
    history_peak: Option<usize>,
    /// 上次检查过的文本和结果，没改动就不重跑。
    checked: Option<(String, Result<usize, String>)>,
    /// 与 `checked` 同步缓存的首批匹配物品（供预览行渲染）。
    preview: Vec<ItemId>,
    pub(super) message: Option<String>,
    /// 这一帧要发出的设置文本。
    pub(super) out: Option<String>,
}

impl Panel {
    fn source_limit(&self) -> usize {
        let Some((pos, exit)) = self.target else {
            return 0;
        };
        *self.limit.get_or_init(|| budget::source_limit(pos, exit))
    }

    pub(super) fn check(&mut self, items: &ItemRegistry) -> Result<usize, String> {
        // 超长粘贴保留在编辑框内，避免复制整份草稿或复用上次的预览。
        let limit = self.source_limit();
        if self.text.len() > limit {
            let over = self.text.len() - limit;
            self.checked = None;
            self.preview.clear();
            return Err(tr_args(
                "ui.script.over_limit",
                &[("over", &over.to_string())],
            ));
        }
        if self.checked.as_ref().is_none_or(|c| c.0 != self.text) {
            let rule = format!("{SCRIPT_PREFIX}{}", self.text);
            let Some((pos, exit)) = self.target else {
                return Err(tr("ui.script.command_failed"));
            };
            let result = if !budget::command_fits(pos, rule_item(exit, &rule)) {
                self.preview.clear();
                Err(tr("ui.script.command_failed"))
            } else {
                match select_rule(items, &rule) {
                    Ok(ids) => {
                        let count = ids.len();
                        self.preview = ids.into_iter().take(PREVIEW_LIMIT).map(ItemId).collect();
                        Ok(count)
                    }
                    Err(e) => {
                        self.preview.clear();
                        Err(e)
                    }
                }
            };
            self.checked = Some((self.text.clone(), result));
        }
        self.checked.as_ref().expect("刚写入").1.clone()
    }

    /// 返回当前脚本首批匹配的物品列表（需在 `check` 后调用）。
    pub(super) fn preview_items(&self) -> &[ItemId] {
        &self.preview
    }

    /// 能通过检查才保存，免得写进一条用不了的规则。
    pub(super) fn save(&mut self, items: &ItemRegistry) -> bool {
        let Some((_, exit)) = self.target else {
            return false;
        };
        if self.check(items).is_err() {
            return false;
        }
        self.out = Some(rule_item(exit, &format!("{SCRIPT_PREFIX}{}", self.text)));
        true
    }

    /// 清掉这个位置的规则。
    pub(super) fn remove(&mut self) {
        if let Some((_, exit)) = self.target {
            self.out = Some(match exit {
                None => filter_item(&[]),
                Some(n) => list_item(n, &[]),
            });
        }
    }
}

impl VoxelUi {
    /// 打开代码窗口；`rule` 是这个位置现有的规则原文。
    pub(super) fn show_script(&mut self, pos: BlockPos, exit: Option<u8>, rule: Option<&str>) {
        let source = rule.and_then(|r| r.strip_prefix(SCRIPT_PREFIX));
        self.script = Panel {
            target: Some((pos, exit)),
            text: source.unwrap_or(TEMPLATE).to_owned(),
            ..Panel::default()
        };
        self.ui.ui.open_external();
        self.ui.notify(UiAction::Opened);
    }

    /// 发出窗口这一帧排下的设置。
    pub(super) fn apply_script(&mut self) {
        let (Some((pos, _)), Some(spec)) = (self.script.target, self.script.out.take()) else {
            return;
        };
        if self.local.online {
            self.local.machine_cmds.push(MachineCmd {
                pos: [pos.x, pos.y, pos.z],
                kind: KIND_CONFIGURE,
                item: spec,
                count: 1,
            });
        } else {
            // 单机设置已删：本机没有可写的管件。
            let _ = spec;
            eprintln!(
                "{}",
                tr_args(
                    "desk.vui.sorter_failed",
                    &[("err", &tr("desk.vui.factory_off"))]
                )
            );
        }
    }
}

#[cfg(test)]
mod tests;
