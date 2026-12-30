//! 暂停菜单的“对局域网开放”：开关本地宿主的对外监听，把地址和在场的人交给界面。

use super::super::Play;
use mw_local_host::LanOptions;
use mw_telemetry::Level;
use mw_ui::i18n::tr_args;
use mw_ui::LanStatus;
use std::path::PathBuf;

/// 记房主用户名的文件，和设置放在一起。
fn name_file() -> Option<PathBuf> {
    Some(crate::storage::directory().ok()?.join("lan-name.txt"))
}

#[derive(Default)]
pub(in crate::voxel_app) struct LanState {
    status: LanStatus,
}

impl LanState {
    /// 对局域网开放时是否给所有人放开了玩法指令。
    pub(in crate::voxel_app) fn cheats_open(&self) -> bool {
        self.status.cheats
    }

    /// 会话快照包含房主，局域网菜单只显示有名字的访客。
    fn set_guests(&mut self, rows: &[(u64, String)]) {
        self.status.players.clear();
        self.status.players.extend(
            rows.iter()
                .filter(|(id, name)| *id != mw_local_host::OWNER_ID && !name.is_empty())
                .map(|(_, name)| name.clone()),
        );
    }
}

impl Play {
    /// 本地宿主接入时初始化一次，随后只在开关、报错和收到名单时更新。
    pub(super) fn init_lan(&mut self) {
        self.lan.status.name = name_file()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|s| s.trim().to_owned())
            .unwrap_or_default();
        self.vui.ui.ui.set_lan(Some(self.lan.status.clone()));
    }

    pub(in crate::voxel_app) fn update_lan_players(&mut self, rows: &[(u64, String)]) {
        if self.lan.status.is_open() {
            self.lan.set_guests(rows);
            self.vui.ui.ui.set_lan(Some(self.lan.status.clone()));
        }
    }

    pub(in crate::voxel_app) fn open_lan(&mut self, name: String, password: String, cheats: bool) {
        let Some(host) = &mut self.host else {
            return;
        };
        let opened = crate::storage::directory()
            .map_err(|e| e.to_string())
            .and_then(|dir| {
                let world = host.dir().file_name().unwrap_or_default();
                let options = LanOptions {
                    name: name.clone(),
                    password,
                    cheats,
                    port: mw_local_host::DEFAULT_PORT,
                    identity_dir: dir.join("lan-identity"),
                    world: world.to_string_lossy().into_owned(),
                    build: option_env!("MW_BUILD").unwrap_or_default().to_owned(),
                    announce: true,
                };
                host.open_lan(&options)
            });
        let status = &mut self.lan.status;
        status.name.clone_from(&name);
        match opened {
            Ok(port) => {
                // 找不到局域网地址（没联网）时只能本机连。
                let ip = mw_local_host::lan_address().unwrap_or([127, 0, 0, 1].into());
                let address = format!("{ip}:{port}");
                if let Some(path) = name_file() {
                    if let Err(e) = std::fs::write(path, &name) {
                        crate::diag::log(Level::Warn, "lan", &e.to_string());
                    }
                }
                let shown_addr =
                    mw_ui::privacy::mask_addr(self.vui.ui.ui.settings.privacy_mode, &address);
                let msg = tr_args("desk.lan.opened", &[("addr", &shown_addr)]);
                status.address = Some(address);
                status.cheats = cheats;
                status.error = None;
                self.push_notice(msg);
            }
            Err(e) => {
                let msg = tr_args("desk.lan.failed", &[("error", &e)]);
                crate::diag::log(Level::Error, "lan", &msg);
                status.error = Some(msg);
            }
        }
        self.vui.ui.ui.set_lan(Some(self.lan.status.clone()));
    }

    pub(in crate::voxel_app) fn close_lan(&mut self) {
        let Some(host) = &mut self.host else {
            return;
        };
        host.close_lan();
        let status = &mut self.lan.status;
        // 放开的指令收回了；世界自己没开作弊的话，房主本地的飞行和速度也复原。
        if std::mem::take(&mut status.cheats) && !mw_local_host::load_cheats(host.dir()) {
            self.overlay.revoke_motion(&mut self.game);
        }
        status.address = None;
        status.players.clear();
        self.vui.ui.ui.set_lan(Some(status.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lan_roster_replaces_guests_and_omits_owner_and_empty_names() {
        let mut lan = LanState::default();
        let owner = mw_local_host::OWNER_ID;
        lan.set_guests(&[
            (owner, "房主".into()),
            (owner + 1, "林间".into()),
            (owner + 2, String::new()),
        ]);
        assert_eq!(lan.status.players, ["林间"]);
        lan.set_guests(&[(owner, "房主".into())]);
        assert!(lan.status.players.is_empty());
    }
}
