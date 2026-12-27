//! 跃迁门与终局勋章在工厂宿主的装配、推进观测与存读档。

use crate::domains::{load_domain, WARP_GATE};
use crate::industry::Industry;
use crate::FactoryState;
use mw_mod_endgame_site::{FactoryVictory, Medal, WarpGateIds, WarpGateSite};
use mw_save::StateStore;
use mw_world::Registry;

/// 解析出宿主物品编号，把跃迁门客户端装进工厂。
pub(crate) fn install_warp_gates(industry: &mut Industry, registry: &Registry) -> WarpGateSite {
    let ids = WarpGateIds::resolve(|k| industry.items().id(k).map(|i| i.0));
    WarpGateSite::install(&mut industry.shop.factory, registry, ids)
}

impl FactoryState {
    /// 推进后同步既有巨构的 6 枚勋章状态（幂等，已授予的不重复写）。
    pub(crate) fn observe_endgame_medals(&mut self) {
        if self.resolvers.has_completed_batch() {
            self.warp_gates.grant_medal(Medal::Resolver);
        }
        if self.star_forges.has_completed_batch() {
            self.warp_gates.grant_medal(Medal::StarForge);
        }
        let (clean_catalyst, primal) = self.catalyst_forges.medal_flags();
        if clean_catalyst {
            self.warp_gates.grant_medal(Medal::CatalystForge);
        }
        if primal {
            self.warp_gates.grant_medal(Medal::Primal);
        }
        if self
            .vault_towers
            .has_full_tower(&self.industry.shop.factory)
        {
            self.warp_gates.grant_medal(Medal::Vault);
        }
    }

    /// 读回跃迁门与勋章状态域；旧存档没有该域时按未通关处理。
    pub(crate) fn load_warp_gate(&mut self, store: &mut dyn StateStore) {
        load_domain(store, WARP_GATE, "跃迁门与终局勋章状态", |b| {
            self.warp_gates.load(b)
        });
    }

    /// 写出跃迁门与勋章状态域。
    pub(crate) fn save_warp_gate(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        if let Err(e) = store.write_state(WARP_GATE, &self.warp_gates.save()) {
            failed.push(format!("{WARP_GATE}：{e}"));
        }
    }

    /// 当前已获得的所有终局勋章（按枚举顺序）。
    pub fn endgame_medals(&self) -> Vec<Medal> {
        self.warp_gates.medals()
    }

    /// 当前存档的工业通关记录（若尚未通关返回 `None`）。
    pub fn factory_victory(&self) -> Option<FactoryVictory> {
        self.warp_gates.victory()
    }

    /// 仅在跃迁门首次激活后返回一次通关事件（幂等，跨存读档不重复发出）。
    pub fn take_factory_victory_event(&mut self) -> Option<FactoryVictory> {
        self.warp_gates.take_victory_event()
    }

    /// 取走跃迁门上次以来的工程进展，给任务书记账。
    pub fn take_warp_gate_milestones(&mut self) -> mw_mod_endgame_site::WarpMilestones {
        self.warp_gates.take_milestones()
    }
}
