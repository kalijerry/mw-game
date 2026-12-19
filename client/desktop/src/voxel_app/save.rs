//! 桌面端世界、背包、叠加层与设置的落盘入口，所有失败同时写入诊断日志与 HUD 通知队列。

use super::Play;

impl Play {
    /// 设置立刻落盘，失败写入诊断日志并推入 HUD 通知队列。
    pub(super) fn save_settings_now(&mut self) {
        if let Err(e) = crate::storage::save_settings(&self.vui.ui.ui.settings) {
            crate::diag::log(mw_telemetry::Level::Warn, "voxel_app", &e);
            eprintln!("{e}");
            self.push_notice(e);
        }
    }

    /// 保存世界、玩家背包与叠加状态；任一失败均推送进 HUD 通知队列。
    pub(super) fn save(&mut self) {
        if self.net.is_some() {
            return;
        }
        if let Err(e) = self.game.save() {
            let msg = mw_ui::i18n::tr_args("desk.save.failed", &[("error", &e)]);
            crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &msg);
            eprintln!("{msg}");
            self.push_notice(msg);
        }
        if let Err(e) = self.vui.save() {
            crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &e);
            eprintln!("{e}");
            self.push_notice(e);
        }
        for e in self.overlay.save() {
            crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &e);
            self.push_notice(e);
        }
        for e in self.overlay.save_vitals(&self.game) {
            crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &e);
            self.push_notice(e);
        }
    }

    /// 正常退出世界时存档并尽力创建一次滚动备份，失败写入日志与 HUD 队列，不阻塞退出。
    pub(super) fn save_on_exit(&mut self) {
        if let Some(session) = &self.net {
            session.disconnect();
            return;
        }
        self.save();
        let Some(dir) = self.world.as_deref() else {
            return;
        };
        let stamp = crate::storage::unique_backup_stamp(dir, "b");
        if let Err(e) = mw_save::backup::create_backup(dir, stamp, 5) {
            let msg = mw_ui::i18n::tr_args("desk.save.backup_failed", &[("error", &e.to_string())]);
            crate::diag::log(mw_telemetry::Level::Warn, "voxel_app", &msg);
            eprintln!("{msg}");
            self.push_notice(msg);
        }
    }
}
