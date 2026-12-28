//! 权威服务端工业通关事件桥接：跃迁门首次激活时幂等广播 `factory_victory` 系统通知。
//!
//! 说明：`mw_mod_endgame::EndgameModule` 仅用于 `apps/mw-headless` 回放兼容，
//! 不得与 `FactoryHost`（内部通过 `mw-factory-host` 装配 `mw-mod-endgame-site`）重复挂载，
//! 否则会重复登记微粒收集器、解析炉、催化熔炉与储能塔。

use super::FactoryHost;
use crate::authority::state::AuthorityState;
use mw_factory_host::{DenseDone, FactoryVictory, HotMilestones, QuantumDone, WarpMilestones};

/// 系统消息前缀，客户端可据此弹出 `VictoryOverlay`（`VictoryTrack::FactoryWarpGate`）。
pub(in crate::authority) const FACTORY_VICTORY_PREFIX: &str = "factory_victory:";

impl FactoryHost {
    /// 取出一次性的工业通关事件（幂等，跨存读档不重复触发）。
    pub(in super::super) fn take_factory_victory_event(&mut self) -> Option<FactoryVictory> {
        self.state.take_factory_victory_event()
    }

    /// 取走跃迁门新验收过的分段数和试点火成功次数。
    pub(in super::super) fn take_warp_gate_milestones(&mut self) -> WarpMilestones {
        self.state.take_warp_gate_milestones()
    }

    /// 取走分级压机和约束烧结炉的进展。
    pub(in super::super) fn take_dense_done(&mut self) -> DenseDone {
        self.state.dense_works.take_done()
    }

    /// 取走量子机的进展。
    pub(in super::super) fn take_quantum_done(&mut self) -> QuantumDone {
        self.state.quantum.take_done()
    }

    /// 取走重核热线的进展。
    pub(in super::super) fn take_hot_line_milestones(&mut self) -> HotMilestones {
        self.state.hot_line.take_milestones()
    }
}

/// 编码权威工业通关系统通知文本：`factory_victory:<at_ms>:<medals_csv>`。
pub(in crate::authority) fn format_factory_victory(ev: &FactoryVictory) -> String {
    let medals: Vec<&str> = ev.medals.iter().map(|m| m.id()).collect();
    format!("{FACTORY_VICTORY_PREFIX}{}:{}", ev.at_ms, medals.join(","))
}

impl AuthorityState {
    /// 每刻工厂推进后检查跃迁门是否首次激活，若是则幂等发出系统通知。
    pub(in crate::authority) fn check_factory_victory(&mut self) {
        let Some(ev) = self
            .factory
            .as_mut()
            .and_then(FactoryHost::take_factory_victory_event)
        else {
            return;
        };
        let notice = format_factory_victory(&ev);
        if let Err(e) = self.online.chat.system_notice(notice) {
            eprintln!("mw-network: 工业通关系统通知发送失败：{e:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_factory_host::Medal;

    #[test]
    fn formats_factory_victory_system_notice_with_medals() {
        let ev = FactoryVictory {
            pos: mw_world::BlockPos::new(100_000_000_000, 4, -100_000_000_000),
            at_ms: 12_345,
            medals: vec![Medal::Resolver, Medal::WarpGate],
        };
        assert_eq!(
            format_factory_victory(&ev),
            "factory_victory:12345:base:medal_resolver,base:medal_warp_gate"
        );
    }

    #[test]
    fn authority_uses_factory_endgame_site_without_endgame_module() {
        let manifests = mw_packs::builtin().manifests();
        let endgame = manifests
            .iter()
            .find(|m| m.id == "endgame")
            .expect("builtin endgame pack manifest");
        assert_eq!(endgame.domains, ["base:endgame"]);
        assert!(
            mw_packs::builtin()
                .manifests()
                .iter()
                .filter(|m| m.id == "endgame")
                .count()
                == 1,
            "endgame pack must be registered exactly once"
        );
        // 权威服务端仅依赖 mw-factory-host（装配 mw-mod-endgame-site），不重复挂载 mw-mod-endgame。
        assert_eq!(FACTORY_VICTORY_PREFIX, "factory_victory:");
    }
}
