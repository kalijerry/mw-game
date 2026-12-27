//! 工厂控制器的程序窗口逻辑：给连上的方块起名，用句式或 Luau 写程序。
//!
//! 视图层见 `controller/view.rs`（使用「暮锻曜仪」工控模态外框，彻底移除裸 `egui::Window`，
//! 同时保留 `Screen::External` 多行编辑原生光标、选区、剪贴板与系统输入法体验）。

mod view;

use super::VoxelUi;
use mw_items::ItemRegistry;
use mw_play::VoxelGame;
use mw_program::{from_luau, parse_sentence, print_sentence, to_luau, Names, Program};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::UiAction;
use mw_world::{BlockPos, BlockRegistry};
use std::collections::BTreeMap;

const PROGRAM: &str = "ctl:program:";
const NAME: &str = "ctl:name:";
const AT: &str = "ctl:at:";

/// 物品名字与键的对照：名字要能唯一指回一个物品才用名字。
pub(super) struct ItemNames<'a> {
    items: &'a ItemRegistry,
    by_name: BTreeMap<&'a str, Option<&'a str>>,
}

impl<'a> ItemNames<'a> {
    pub(super) fn new(items: &'a ItemRegistry) -> Self {
        let mut by_name = BTreeMap::new();
        for id in items.ids() {
            let item = items.get(id);
            by_name
                .entry(item.name.as_str())
                .and_modify(|key| *key = None)
                .or_insert(Some(item.key.as_str()));
        }
        Self { items, by_name }
    }
}

impl Names for ItemNames<'_> {
    fn name(&self, key: &str) -> Option<&str> {
        let name = self.items.get(self.items.id(key)?).name.as_str();
        (self.by_name.get(name) == Some(&Some(key))).then_some(name)
    }

    fn key(&self, word: &str) -> Option<&str> {
        match self.items.id(word) {
            Some(id) => Some(&self.items.get(id).key),
            None => self.by_name.get(word).copied().flatten(),
        }
    }
}

/// 一个连上的方块：位置、方块名、现用名字和正在编辑的名字。
pub(super) struct Device {
    pub(super) at: BlockPos,
    pub(super) block: String,
    pub(super) saved: String,
    pub(super) label: String,
}

#[derive(Default)]
pub(super) struct Panel {
    pub(super) pos: Option<BlockPos>,
    /// 正在用 Luau 编辑；否则是句式。
    pub(super) luau: bool,
    pub(super) text: String,
    pub(super) devices: Vec<Device>,
    pub(super) message: Option<String>,
    // 仅在程序变化时更新提示，避免每帧生成发送文本。保存仍核对最终内容。
    setting_error: Option<String>,
    /// 这一帧要发出的设置文本。
    pub(super) out: Vec<String>,
}

impl Panel {
    fn load(&mut self, game: &VoxelGame, names: &dyn Names, config: &[String]) {
        self.devices.clear();
        self.text.clear();
        self.message = None;
        self.setting_error = None;
        for line in config {
            if let Some(source) = line.strip_prefix(PROGRAM) {
                match from_luau(source) {
                    Ok(p) => {
                        self.text = self.print(&p.program, names);
                        self.setting_error = Self::setting(&p.program).err();
                    }
                    Err(e) => self.message = Some(e.to_string()),
                }
            } else if let Some((at, label)) = line.strip_prefix(AT).and_then(|r| r.split_once(':'))
            {
                let mut v = at.split(',').filter_map(|n| n.parse().ok());
                let (Some(x), Some(y), Some(z)) = (v.next(), v.next(), v.next()) else {
                    continue;
                };
                let at = BlockPos::new(x, y, z);
                self.devices.push(Device {
                    at,
                    block: block_name(game, names, at),
                    saved: label.to_owned(),
                    label: label.to_owned(),
                });
            }
        }
    }

    fn print(&self, program: &Program, names: &dyn Names) -> String {
        if self.luau {
            to_luau(program)
        } else {
            print_sentence(program, names)
        }
    }

    pub(super) fn parse(&self, names: &dyn Names) -> Result<Program, mw_program::Error> {
        let parsed = if self.luau {
            from_luau(&self.text)
        } else {
            parse_sentence(&self.text, names)
        };
        parsed.map(|p| p.program)
    }

    /// 换一种写法；现有文本读不懂时留在原处并说明原因。
    pub(super) fn switch(&mut self, luau: bool, names: &dyn Names) {
        if luau == self.luau {
            return;
        }
        match self.parse(names) {
            Ok(program) => {
                self.luau = luau;
                self.text = self.print(&program, names);
                self.setting_error = Self::setting(&program).err();
                self.message = None;
            }
            Err(e) => self.message = Some(e.to_string()),
        }
    }

    /// 找出程序引用但连线设备列表里尚未命名的设备标签（实时高亮提醒用）。
    pub(super) fn unmatched_labels(&self, program: &Program) -> Vec<String> {
        program
            .labels()
            .into_iter()
            .filter(|l| !self.devices.iter().any(|d| d.label.trim() == *l))
            .map(str::to_owned)
            .collect()
    }

    fn setting(program: &Program) -> Result<String, String> {
        let setting = format!("{PROGRAM}{}", to_luau(program));
        mw_net::AuthorityCommand::check_factory_setting(&setting).map_err(|e| e.to_string())?;
        Ok(setting)
    }

    fn edited(&mut self, names: &dyn Names) {
        self.message = None;
        self.setting_error = self.parse(names).ok().and_then(|p| Self::setting(&p).err());
    }

    /// 改过的名字和整份程序排进发送队列。
    pub(super) fn save(&mut self, names: &dyn Names) {
        let program = match self.parse(names) {
            Ok(program) => program,
            Err(e) => {
                self.message = Some(e.to_string());
                return;
            }
        };
        let setting = match Self::setting(&program) {
            Ok(setting) => setting,
            Err(e) => {
                self.setting_error = Some(e);
                return;
            }
        };
        self.setting_error = None;
        let mut changes = Vec::new();
        for d in &mut self.devices {
            let label = d.label.trim();
            if label == d.saved {
                continue;
            }
            if label.chars().count() > mw_program::MAX_LABEL {
                self.message = Some(format!("设备名最多 {} 个字符", mw_program::MAX_LABEL));
                return;
            }
            let spec = format!("{NAME}{},{},{}:{label}", d.at.x, d.at.y, d.at.z);
            if let Err(e) = mw_net::AuthorityCommand::check_factory_setting(&spec) {
                self.message = Some(e.to_string());
                return;
            }
            changes.push((&mut d.saved, label, spec));
        }
        for (saved, label, spec) in changes {
            label.clone_into(saved);
            self.out.push(spec);
        }
        self.out.push(setting);
        let missing: Vec<_> = program
            .labels()
            .into_iter()
            .filter(|l| !self.devices.iter().any(|d| d.saved == *l))
            .collect();
        self.message = Some(if missing.is_empty() {
            tr("ui.controller.saved")
        } else {
            tr_args("ui.controller.missing", &[("names", &missing.join("、"))])
        });
    }
}

fn block_name(game: &VoxelGame, names: &dyn Names, at: BlockPos) -> String {
    let def = game.block(at).and_then(|id| game.registry().def(id));
    let key = def.map_or("", |d| d.name.as_str());
    let short = key.strip_prefix("base:").unwrap_or(key);
    names.name(short).unwrap_or(short).to_owned()
}

impl VoxelUi {
    /// 打开控制器窗口；`config` 是这一格现有的设置文本行。
    pub(super) fn show_controller(&mut self, game: &VoxelGame, pos: BlockPos, config: &[String]) {
        self.controller.pos = Some(pos);
        self.controller
            .load(game, &ItemNames::new(self.ui.items()), config);
        self.ui.ui.open_external();
        self.ui.notify(UiAction::Opened);
    }

    /// 发出窗口这一帧排下的设置。
    pub(super) fn apply_controller(&mut self) {
        let Some(pos) = self.controller.pos else {
            return;
        };
        for spec in std::mem::take(&mut self.controller.out) {
            if self.local.online {
                self.local.machine_cmds.push(super::machine::MachineCmd {
                    pos: [pos.x, pos.y, pos.z],
                    kind: super::machine::KIND_CONFIGURE,
                    item: spec,
                    count: 1,
                });
            } else {
                // 单机设置已删：本机没有可写的管件。
                let _ = spec;
                self.controller.message = Some(tr("desk.vui.factory_off"));
            }
        }
    }
}

#[cfg(test)]
mod tests;
