//! 从 `site` 拆出：`press_site`。

use super::*;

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
        let handled = self.press_rig(game, pos, &action.key, remote);
        let handled = handled.or_else(|| self.press_station(game, &action.key, &actions, remote));
        if let Some(failed) = handled {
            // 联机页面每秒重新查询；单机这里直接重读。
            if let Some(page) = (!remote).then(|| game.site_page_at(pos)).flatten() {
                self.show_site(game, pos, &page, false);
            }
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
            let failed = self
                .ui
                .with_survival(|s| game.move_specimen(s, pos, &action.key))
                .err()
                .map(|e| tr_args("desk.vui.site_failed", &[("err", &e)]));
            if let Some(page) = game.site_page_at(pos) {
                self.show_site(game, pos, &page, false);
            }
            return failed;
        }
        if action.key == "register" || action.key.starts_with("unlock:") {
            let failed = self.press_research(game, &action.key);
            // 联机页面每秒重新查询；单机这里直接重读。
            if !remote {
                if let Some(page) = game.site_page_at(pos) {
                    self.show_site(game, pos, &page, false);
                }
            }
            return failed;
        }
        if let Some((_, item, n)) = transfer(&action.key) {
            let put = mw_play::parse_put(&action.key).is_some();
            if remote {
                self.local.machine_cmds.push(MachineCmd {
                    pos: [pos.x, pos.y, pos.z],
                    kind: if put { KIND_INSERT } else { KIND_TAKE },
                    item: item.to_owned(),
                    count: n,
                });
                return None;
            }
            let failed = self
                .ui
                .with_survival(|s| match put {
                    true => game.put_input(s, pos, item, n),
                    false => game.take_output(s, pos, item, n),
                })
                .err()
                .map(|e| tr_args("desk.vui.site_failed", &[("err", &e)]));
            if let Some(page) = game.site_page_at(pos) {
                self.show_site(game, pos, &page, false);
            }
            return failed;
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
        let failed = game
            .site_press(pos, action)
            .err()
            .map(|e| tr_args("desk.vui.site_failed", &[("err", &e)]));
        if let Some(page) = game.site_page_at(pos) {
            self.show_site(game, pos, &page, false);
        }
        failed
    }
}
