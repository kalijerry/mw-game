//! 从 `site` 拆出：`press_site`。

use super::*;

/// 单机的站点操作已删：联机站点的设置由服务端执行，本机只给这句。
const LOCAL_SETTING_REFUSED: &str = "联机设置需由服务端执行";

impl VoxelUi {
    /// 站点页按钮：发命令并刷新页面，失败时返回给玩家看的提示。
    pub fn press_site(&mut self, game: &mut VoxelGame, index: usize) -> Option<String> {
        let OpenSite {
            pos,
            actions,
            remote,
            ..
        } = self.site_at.clone()?;
        let action = actions.get(index)?;
        if site_station::bottleneck_pos(&action.key).is_some() {
            return None;
        }
        if let Some(said) = press_infusion::missing(
            &action.key,
            &self.site_at.as_ref()?.on_table,
            self.ui.items(),
        ) {
            return Some(said);
        }
        if let Some(said) = self.nothing_to_put(&action.key) {
            return Some(said);
        }
        if action.key == ONE_CLICK || action.key == WITH_HALL {
            return self.press_build(game, pos, action.key == WITH_HALL);
        }
        if let Some(id) = mw_play::parse_print(&action.key) {
            self.open_print(game, pos, id);
            return None;
        }
        if let Some(said) = self.press_gaps(game, &action.key) {
            return said;
        }
        if let Some(said) = self.press_raise(game, pos, &action.key) {
            return said;
        }
        let handled = self.press_rig(pos, &action.key, remote);
        let handled = handled.or_else(|| self.press_station(&action.key, &actions, remote));
        if let Some(failed) = handled {
            return failed;
        }
        if action.key.starts_with("specimen_") {
            if remote {
                self.local.machine_cmds.push(MachineCmd {
                    pos: [pos.x, pos.y, pos.z],
                    kind: KIND_CONFIGURE,
                    item: format!("specimen:{}", action.key),
                    count: 1,
                });
                return None;
            }
            return Some(tr_args(
                "desk.vui.site_failed",
                &[("err", LOCAL_SETTING_REFUSED)],
            ));
        }
        if action.key == "register" || action.key.starts_with("unlock:") {
            return self.press_research(game, &action.key);
        }
        if let Some((_, item, n)) = transfer(&action.key) {
            let kind = if mw_play::parse_put(&action.key).is_some() {
                KIND_INSERT
            } else if mw_play::parse_draw(&action.key).is_some() {
                KIND_WITHDRAW
            } else {
                KIND_TAKE
            };
            if remote {
                self.local.machine_cmds.push(MachineCmd {
                    pos: [pos.x, pos.y, pos.z],
                    kind,
                    item: item.to_owned(),
                    count: n,
                });
                return None;
            }
            return Some(tr_args(
                "desk.vui.site_failed",
                &[("err", LOCAL_SETTING_REFUSED)],
            ));
        }
        if remote {
            // 页面等服务端落定后重新查询再刷新。
            self.local.machine_cmds.push(MachineCmd {
                pos: [pos.x, pos.y, pos.z],
                kind: KIND_CONFIGURE,
                item: format!("site:{}", action.key),
                count: 1,
            });
            return None;
        }
        Some(tr_args(
            "desk.vui.site_failed",
            &[("err", "工厂模块已停用")],
        ))
    }
}
