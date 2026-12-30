//! 桌面端落盘入口：设置、地图与路标的写盘，所有失败同时写入诊断日志与 HUD 通知队列。
//! 世界、背包与玩家状态由服务端（本地宿主或远端）保存，这里不再写它们。

use super::Play;
use crate::probe::timed;
use mw_telemetry::Level;
use mw_ui::i18n::tr_args;

impl Play {
    /// 设置立刻落盘，失败写入诊断日志并推入 HUD 通知队列。
    pub(super) fn save_settings_now(&mut self) {
        let saved = crate::storage::save_settings(&self.vui.ui.ui.settings);
        if let Some(e) = saved.unwrap_or_else(Some) {
            crate::diag::log(Level::Warn, "voxel_app", &e);
            eprintln!("{e}");
            self.push_notice(e);
        }
    }

    /// 同步保存本地宿主世界及本机地图，供系统切后台和自动化使用。
    pub(crate) fn save(&mut self) {
        timed("save", || self.write_snapshot(true));
    }

    /// 游戏内手动保存本地宿主世界时，将世界和地图写入交给后台。
    pub(super) fn save_manually(&mut self) {
        timed("save", || self.write_snapshot(false));
    }

    fn write_snapshot(&mut self, wait_for_host: bool) -> bool {
        if self.save_host(wait_for_host) || self.net.is_some() {
            return true;
        }
        let mut saved = true;
        for e in self.overlay.save(true) {
            crate::diag::log(Level::Error, "voxel_app", &e);
            self.push_notice(e);
            saved = false;
        }
        saved
    }

    /// 正常退出世界时存档并尽力创建一次滚动备份，失败写入日志与 HUD 队列，不阻塞退出。
    pub(crate) fn save_on_exit(&mut self) {
        if timed("save.close", || self.close_host()) {
            return;
        }
        if let Some(session) = &self.net {
            session.disconnect();
            return;
        }
        if !self.write_snapshot(true) {
            return;
        }
        let Some(dir) = self.world.as_deref() else {
            return;
        };
        let stamp = crate::storage::unique_backup_stamp(dir, "b");
        if let Err(e) = timed("save.backup", || {
            mw_save::backup::create_backup(dir, stamp, 5)
        }) {
            let msg = tr_args("desk.save.backup_failed", &[("error", &e.to_string())]);
            crate::diag::log(Level::Warn, "voxel_app", &msg);
            eprintln!("{msg}");
            self.push_notice(msg);
        }
    }
}
