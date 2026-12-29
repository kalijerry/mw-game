//! 路标分组按键切换与聊天分享的逻辑（发送队列、隐私确认与接收收件箱）。

use super::wp_ui::logic::dim_label;
use super::Overlay;
use mw_chat::Kind;
use mw_mod_waypoints::{format_share, Mark, SharedWaypoint, GROUP_MAX};
use mw_ui::i18n::{tr, tr_args};

/// 接收端内存保留的分享路标条数上限。
pub(crate) const MAX_SHARED_INBOX: usize = 16;

/// 一条收到的分享路标记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedEntry {
    /// 发送方玩家编号（本地回显为 `0`）。
    pub sender: u64,
    /// 解析后的分享路标。
    pub wp: SharedWaypoint,
}

/// 清理并校验界面输入的分组名（空串或 `"-"` 表示未分组）。
pub(super) fn normalize_group_input(raw: &str) -> Result<String, String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .collect();
    if cleaned.is_empty() || cleaned == "-" {
        return Ok(String::new());
    }
    if cleaned.chars().count() > GROUP_MAX {
        return Err(tr_args(
            "desk.wp.group_err_invalid",
            &[("max", &GROUP_MAX.to_string())],
        ));
    }
    Ok(cleaned)
}

impl Overlay {
    /// 当前激活分组筛选项的展示文字。
    pub(super) fn group_filter_label(&self) -> String {
        match self.map.group_filter.as_deref() {
            None => tr("desk.wp.group_all"),
            Some("") => tr("desk.wp.group_none"),
            Some(g) => g.to_owned(),
        }
    }

    /// 供快捷键循环的分组列表：`[全部分组, 各非空分组..., (若同时存在则含未分组)]`。
    pub(super) fn group_cycle_options(&self) -> Vec<Option<String>> {
        let mut out = vec![None];
        let groups = self.waypoints.groups();
        if groups.is_empty() {
            return out;
        }
        let has_ungrouped = self
            .waypoints
            .all_marks()
            .iter()
            .any(|d| d.mark.group.is_empty());
        for g in groups {
            out.push(Some(g));
        }
        if has_ungrouped {
            out.push(Some(String::new()));
        }
        out
    }

    /// 快捷键循环切换当前显示的路标分组（`reverse` 为真时反向）。
    pub fn cycle_waypoint_group(&mut self, reverse: bool) {
        let options = self.group_cycle_options();
        if options.len() <= 1 {
            self.map.group_filter = None;
            *self.wp_ui.pending_note.borrow_mut() = Some(tr("desk.wp.group_no_groups"));
            return;
        }
        let cur = options
            .iter()
            .position(|o| o == &self.map.group_filter)
            .unwrap_or(0);
        let next = if reverse {
            (cur + options.len() - 1) % options.len()
        } else {
            (cur + 1) % options.len()
        };
        self.map.group_filter = options[next].clone();
        let label = self.group_filter_label();
        *self.wp_ui.pending_note.borrow_mut() =
            Some(tr_args("desk.wp.group_switched", &[("group", &label)]));
    }

    /// 判断路标是否满足当前激活的分组筛选。
    pub(super) fn group_matches(&self, m: &Mark) -> bool {
        match self.map.group_filter.as_deref() {
            None => true,
            Some(target) => m.group == target,
        }
    }

    /// 取出待经联机聊天发送的路标分享消息。
    pub fn take_share_outbox(&mut self) -> Vec<String> {
        std::mem::take(self.wp_ui.share_outbox.get_mut())
    }

    /// 请求分享指定路标：隐私模式开启时先弹出确认，不悄悄发空或假坐标。
    pub(super) fn request_share_waypoint(&mut self, dim: &str, name: &str) -> Option<String> {
        if self.privacy {
            self.wp_ui.view.get_mut().share_confirm = Some((dim.to_owned(), name.to_owned()));
            return None;
        }
        match self.send_share_waypoint(dim, name) {
            Ok(msg) | Err(msg) => Some(msg),
        }
    }

    /// 执行发送路标分享（由用户直接点击或隐私确认后调用，发送真实坐标）。
    pub(super) fn send_share_waypoint(&mut self, dim: &str, name: &str) -> Result<String, String> {
        let target = self
            .waypoints
            .all_marks()
            .into_iter()
            .find(|d| d.dim == dim && d.mark.name == name)
            .ok_or_else(|| tr("desk.wp.shared_missing"))?;
        let line = format_share(
            &target.dim,
            target.mark.pos,
            &target.mark.name,
            &target.mark.group,
        )?;
        if self.net.is_some() {
            self.wp_ui.share_outbox.get_mut().push(line);
        } else {
            let text = self.format_shared_chat_line(
                0,
                &SharedWaypoint {
                    dim: target.dim,
                    pos: target.mark.pos,
                    name: target.mark.name.clone(),
                    group: target.mark.group,
                },
            );
            self.chat.say(Kind::Player, text, self.now);
        }
        Ok(tr_args(
            "desk.wp.share_sent",
            &[("name", &target.mark.name)],
        ))
    }

    /// 格式化收到的分享路标在聊天框中的显示文字（隐私模式下遮罩坐标，不改真实数据）。
    pub fn format_shared_chat_line(&self, sender: u64, wp: &SharedWaypoint) -> String {
        let [x, y, z] = wp.pos;
        let sx = mw_ui::privacy::mask_text(self.privacy, x.to_string());
        let sy = mw_ui::privacy::mask_text(self.privacy, y.to_string());
        let sz = mw_ui::privacy::mask_text(self.privacy, z.to_string());
        let dim = dim_label(&wp.dim);
        if wp.group.is_empty() {
            tr_args(
                "desk.wp.share_chat_line",
                &[
                    ("name", &self.player_name(sender)),
                    ("point", &wp.name),
                    ("dim", &dim),
                    ("x", &sx),
                    ("y", &sy),
                    ("z", &sz),
                ],
            )
        } else {
            tr_args(
                "desk.wp.share_chat_line_group",
                &[
                    ("name", &self.player_name(sender)),
                    ("point", &wp.name),
                    ("dim", &dim),
                    ("group", &wp.group),
                    ("x", &sx),
                    ("y", &sy),
                    ("z", &sz),
                ],
            )
        }
    }

    /// 收入一条经 `parse_share` 校验过的分享路标，有界去重。
    pub fn receive_shared_waypoint(&mut self, sender: u64, wp: SharedWaypoint) {
        let inbox = &mut self.wp_ui.shared_inbox;
        inbox.retain(|e| {
            !(e.sender == sender
                && e.wp.dim == wp.dim
                && e.wp.name == wp.name
                && e.wp.pos == wp.pos
                && e.wp.group == wp.group)
        });
        if inbox.len() >= MAX_SHARED_INBOX {
            inbox.remove(0);
        }
        inbox.push(SharedEntry { sender, wp });
    }

    /// 将收件箱中的一条分享路标写入本地路标簿（联机与默认宿主模式自动同步到权威服务端）。
    pub(super) fn accept_shared_waypoint(&mut self, idx: usize) -> Result<String, String> {
        if idx >= self.wp_ui.shared_inbox.len() {
            return Err(tr("desk.wp.shared_missing"));
        }
        let entry = self.wp_ui.shared_inbox.remove(idx);
        let wp = entry.wp;
        let dim = if self.waypoints.dim().contains('-') {
            wp.dim.replace(':', "-")
        } else if wp.dim.contains(':') {
            wp.dim
        } else {
            wp.dim.replacen('-', ":", 1)
        };
        self.waypoints.add_with(&dim, &wp.name, wp.pos, 7, true)?;
        if !wp.group.is_empty() {
            self.waypoints.set_group_in(&dim, &wp.name, &wp.group)?;
        }
        Ok(tr_args("desk.wp.shared_added", &[("name", &wp.name)]))
    }

    /// 忽略并移除收件箱中的一条分享路标。
    pub(super) fn dismiss_shared_waypoint(&mut self, idx: usize) {
        if idx < self.wp_ui.shared_inbox.len() {
            self.wp_ui.shared_inbox.remove(idx);
        }
    }
}
