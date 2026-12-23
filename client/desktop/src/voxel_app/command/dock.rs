//! 俯视指挥台工程工具坞动作分发与只读状态快照（独立于 `command.rs` 以遵守 300 行红线）。
use super::{Command, Play};
use mw_command::Area;
use mw_crew::MAX_LAYERS;
use mw_play::CrewStatusView;
use winit::keyboard::KeyCode as Key;

/// 底部工程工具坞可点击交互事件（与键盘快捷键完全等价）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::voxel_app) enum CommandDockAction {
    Order(Key),
    StepLayers(i32),
    StepCut(i32),
    ResetCut,
    ToggleKeepSites,
    ToggleTop,
    Close,
}

/// 工程工具坞与侧边状态卡渲染所需的只读快照。
#[derive(Clone, Debug, Default)]
pub(in crate::voxel_app) struct CommandDockSnapshot {
    pub marks: usize,
    pub area_size: Option<[i32; 2]>,
    pub layers: i32,
    pub cut: Option<i32>,
    pub keeps: bool,
    pub crew: CrewStatusView,
}

impl Command {
    /// 汇总当前框选尺寸、层数、切面与工程队状态，供工具坞绘制。
    pub(in crate::voxel_app) fn dock_snapshot(
        &self,
        cut: Option<i32>,
        keeps: bool,
        crew: CrewStatusView,
    ) -> Option<CommandDockSnapshot> {
        let v = self.view.as_ref()?;
        let area_size = match (v.drag, v.hover) {
            (Some(a), Some(b)) => Some(Area::drag([a[0], a[2]], [b[0], b[2]]).size()),
            _ => self.marks.areas().last().map(Area::size),
        };
        Some(CommandDockSnapshot {
            marks: self.marks.areas().len(),
            area_size,
            layers: self.layers(),
            cut,
            keeps,
            crew,
        })
    }
}

impl Play {
    /// 可选工具坞动作快捷分发。
    pub(in crate::voxel_app) fn finish_dock(&mut self, action: Option<CommandDockAction>) {
        if let Some(a) = action {
            self.command_dock_action(a);
        }
    }

    /// 分发来自底部工程工具坞鼠标点击的操作（与快捷键双通道完全等价）。
    pub(in crate::voxel_app) fn command_dock_action(&mut self, action: CommandDockAction) {
        match action {
            CommandDockAction::Order(key) => self.command_order(key),
            CommandDockAction::StepLayers(delta) => {
                let next = (self.command.extra_layers + delta).clamp(0, MAX_LAYERS - 1);
                self.command.extra_layers = next;
            }
            CommandDockAction::StepCut(delta) => {
                if delta < 0 {
                    self.command_order(Key::BracketLeft);
                } else {
                    self.command_order(Key::BracketRight);
                }
            }
            CommandDockAction::ResetCut => self.command_order(Key::Backslash),
            CommandDockAction::ToggleKeepSites => self.command_order(Key::KeyK),
            CommandDockAction::ToggleTop => {
                if let Some(v) = &mut self.command.view {
                    v.rig.toggle_top();
                }
            }
            CommandDockAction::Close => self.close_command(),
        }
    }
}
