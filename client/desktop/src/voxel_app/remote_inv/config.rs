//! 配置反馈跟随实际发出的命令。只在本局内短暂保留原文，玩家主动复制才写剪贴板。

use super::RemoteInv;
use crate::voxel_ui::MachineCmd;
use mw_net::{CommandFailure, PredictionId};
use mw_ui::i18n::{tr, tr_args};
use mw_world::Coord;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

// 仅限制找回副本，不截断、不拒绝正常发送的命令。
const LIFETIME: Duration = Duration::from_secs(5 * 60);
const COPY_KEYS: [egui::Key; 8] = {
    use egui::Key::*;
    [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8]
};
const COPIES: usize = COPY_KEYS.len();
const COPY_BYTES: usize = 8192;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Target {
    pos: [Coord; 3],
    serial: u64,
}

impl Target {
    fn label(self, key: &str, reason: &str) -> String {
        let [x, y, z] = self.pos;
        tr_args(
            key,
            &[
                ("pos", &format!("{x}, {y}, {z}")),
                ("n", &self.serial.to_string()),
                ("reason", reason),
            ],
        )
    }
}

struct Draft {
    target: Target,
    text: String,
    available: bool,
    created: Instant,
}

#[derive(Default)]
pub(super) struct Copies {
    serial: u64,
    drafts: VecDeque<Draft>,
}

impl Copies {
    pub(super) fn expire(&mut self, now: Instant) {
        self.drafts
            .retain(|d| now.duration_since(d.created) < LIFETIME);
    }

    pub(super) fn prepare(&mut self, c: &MachineCmd) -> Option<Target> {
        if !c.is_configuration() {
            return None;
        }
        self.serial += 1;
        let target = Target {
            pos: c.pos,
            serial: self.serial,
        };
        let text = mw_play::parse_rule(&c.item)
            .and_then(|(_, rule)| rule.strip_prefix(mw_play::SCRIPT_PREFIX))
            .or_else(|| c.item.strip_prefix("ctl:program:"))
            .unwrap_or(&c.item);
        if !text.is_empty() && text.len() <= COPY_BYTES {
            if self.drafts.len() == COPIES {
                self.drafts.pop_front();
            }
            self.drafts.push_back(Draft {
                target,
                text: text.to_owned(),
                available: false,
                created: Instant::now(),
            });
        }
        Some(target)
    }

    pub(super) fn failed(
        &mut self,
        target: Target,
        failure: CommandFailure,
        reason: Option<String>,
    ) -> String {
        let key = match failure {
            CommandFailure::NotSent => "desk.net.config_unsent",
            CommandFailure::NotExecuted => "desk.net.config_rejected",
            CommandFailure::Unknown => "desk.net.config_unknown",
        };
        let reason = reason.unwrap_or_else(|| tr("desk.net.config_refused"));
        let mut note = target.label(key, &reason);
        if let Some(draft) = self.drafts.iter_mut().find(|d| d.target == target) {
            draft.available = true;
            note.push_str(&tr("desk.net.config_recover"));
        }
        note
    }
}

impl RemoteInv {
    pub(in crate::voxel_app) fn finish_config(
        &mut self,
        key: PredictionId,
        failure: Option<CommandFailure>,
        reason: Option<String>,
    ) -> Option<String> {
        let super::Feedback::Config(target) = self.tell.get(&key).copied()? else {
            return None;
        };
        self.tell.remove(&key);
        if let Some(failure) = failure {
            return Some(self.copies.failed(target, failure, reason));
        }
        self.copies.drafts.retain(|d| d.target != target);
        None
    }

    // 重连仍可能核账成功，保留预测号和坐标直到收到最终结论，原文不跨连接。
    pub(in crate::voxel_app) fn suspend_configs(&mut self, disconnected: bool) -> Vec<String> {
        self.copies.drafts.clear();
        let mut notes = Vec::new();
        if disconnected {
            self.tell.retain(|key, feedback| {
                if let super::Feedback::Config(target) = feedback {
                    notes.push(target.label("desk.net.config_unknown", ""));
                    self.pending.remove(key);
                    return false;
                }
                true
            });
        }
        notes
    }

    pub(in crate::voxel_app) fn draw_config_copies(&self, ctx: &egui::Context) {
        if !self.copies.drafts.iter().any(|d| d.available) {
            return;
        }
        // 暂停页先处理指针事件，叠加按钮会穿透到底下的退出等操作。
        egui::Area::new(egui::Id::new("config_copies"))
            .anchor(egui::Align2::RIGHT_BOTTOM, [-12.0, -12.0])
            .interactable(false)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.label(tr("desk.net.config_copies"));
                let drafts = self.copies.drafts.iter().rev().filter(|d| d.available);
                for (key, draft) in COPY_KEYS.into_iter().zip(drafts) {
                    let label = draft.target.label("desk.net.config_copy", "");
                    ui.label(format!("Ctrl+{}  {label}", key.name()));
                    if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(key)) {
                        ctx.copy_text(draft.text.clone());
                    }
                }
            });
    }
}

#[cfg(test)]
mod tests;
