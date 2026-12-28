//! 权威服务端魔法主线通关与失稳状态桥接：首次通关时幂等广播 `magic_victory` 系统通知。

use super::FactoryHost;
use crate::authority::state::AuthorityState;
use mw_coord::Coord;
use mw_packs::{
    MagicProgressSnapshot, MagicVictorySettled, MagicVictorySnapshot, WarpView, MAGIC_VICTORY_ID,
};

/// 系统消息前缀，客户端可据此弹出 `VictoryOverlay`（`VictoryTrack::Pack("magic")`）。
pub(in crate::authority) const MAGIC_VICTORY_PREFIX: &str = "magic_victory:";

impl FactoryHost {
    /// 只读魔法进度快照；未装配魔法站点宿主时为 `None`。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in super::super) fn magic_progress(&self) -> Option<&MagicProgressSnapshot> {
        self.state.sites.as_ref()?.snapshot()
    }

    /// 只读魔法主线通关快照（含基于当前研究/核心/祭坛视图的即时报告）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in super::super) fn magic_victory_snapshot(&self) -> Option<MagicVictorySnapshot> {
        let sites = self.state.sites.as_ref()?;
        mw_packs::magic_victory_snapshot(sites.sim())
    }

    /// 读取 `pos` 处注谐台的失稳状态视图。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in super::super) fn magic_warp_view(&self, pos: [Coord; 3]) -> Option<WarpView> {
        let sites = self.state.sites.as_ref()?;
        mw_packs::magic_warp_view(sites.sim(), pos)
    }

    /// 取出一次性的魔法主线通关事件（幂等，跨存读档不重复触发）。
    pub(in super::super) fn take_magic_victory_event(&mut self) -> Option<MagicVictorySettled> {
        let sites = self.state.sites.as_mut()?;
        let ev = sites
            .snapshot::<MagicProgressSnapshot>()?
            .pending_victory()?;
        sites
            .system_command(MAGIC_VICTORY_ID, 1, "ack_victory")
            .ok()?;
        Some(ev)
    }
}

/// 编码权威魔法通关系统通知文本：`magic_victory:<at_ms>:<completed_count>`。
pub(in crate::authority) fn format_magic_victory(ev: &MagicVictorySettled) -> String {
    format!(
        "{MAGIC_VICTORY_PREFIX}{}:{}",
        ev.settled_at_ms, ev.completed_count
    )
}

impl AuthorityState {
    /// 每刻工厂推进后检查魔法主线是否首次通关，若是则幂等发出系统通知。
    pub(in crate::authority) fn check_magic_victory(&mut self) {
        let Some(ev) = self
            .factory
            .as_mut()
            .and_then(FactoryHost::take_magic_victory_event)
        else {
            return;
        };
        let notice = format_magic_victory(&ev);
        if let Err(e) = self.online.chat.system_notice(notice) {
            eprintln!("mw-network: 魔法通关系统通知发送失败：{e:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_magic_victory_system_notice() {
        let ev = MagicVictorySettled {
            settled_at_ms: 5_000,
            completed_count: 5,
        };
        assert_eq!(format_magic_victory(&ev), "magic_victory:5000:5");
    }
}
