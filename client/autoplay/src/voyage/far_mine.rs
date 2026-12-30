//! 远外域采钨/铀以及外域钻机、货运发射台搭建步骤。

use super::{
    plan_cargo_port_layout, plan_drill_layout, VoyagePlacement, VoyagePlan, FAR_ORE_TUNGSTEN,
    FAR_ORE_URANIUM, FAR_TUNGSTEN_STOCK,
};
use crate::bot::{Bot, Stuck};
use mw_world::{BlockId, BlockPos, BlockRegistry};

pub(super) fn check_tungsten_cargo(before: u32, cargo: u32, after: u32) -> Result<u32, Stuck> {
    if cargo < FAR_TUNGSTEN_STOCK || after < cargo {
        return Err(format!(
            "已回主世界，钨矿回执不足（采前 {before}、返航前 {cargo}、返航后 {after}，至少需 {FAR_TUNGSTEN_STOCK}）"
        ));
    }
    Ok(cargo.saturating_sub(before))
}

impl Bot {
    /// 在主世界按钨矿的采收要求先备合用的镐。
    pub(super) fn prepare_far_pick(&mut self, depth: u32) -> Result<(), Stuck> {
        let block = self
            .voyage_block_id(FAR_ORE_TUNGSTEN)
            .ok_or_else(|| "注册表中缺少远外域钨矿方块".to_owned())?;
        if let Some(req) = self.game.registry().harvest(block) {
            self.arm(req.kind, req.min_tier, depth)?;
        }
        Ok(())
    }

    /// 按物品/方块键在注册表中查找对应的 [`BlockId`]（兼容可选的 `base:` 前缀）。
    pub(crate) fn voyage_block_id(&self, key: &str) -> Option<BlockId> {
        let reg = self.game.registry();
        let bare = key.strip_prefix("base:").unwrap_or(key);
        reg.lookup(&format!("base:{bare}"))
            .or_else(|| reg.lookup(bare))
    }

    /// 在远外域直接开采指定矿石（绕过主世界 `sources.rs` 的野矿过滤），返回本次新增数量。
    pub(crate) fn mine_far_ore(&mut self, ore_key: &str, need: u32) -> Result<u32, Stuck> {
        if need == 0 {
            return Ok(0);
        }
        self.require_far_dimension(&format!("开采 {ore_key}"))?;
        let block = self
            .voyage_block_id(ore_key)
            .ok_or_else(|| format!("注册表中缺少远外域矿石方块 {ore_key}"))?;
        let before = self.have(ore_key);
        let want = self.free(ore_key).saturating_add(need);
        self.chasing.push(ore_key.to_owned());
        let mined = self.dig_for(ore_key, block, want);
        self.chasing.pop();
        mined?;
        self.require_far_dimension(&format!("开采 {ore_key} 后核对背包"))?;
        let gained = self.have(ore_key).saturating_sub(before);
        if gained < need {
            return Err(format!("远外域 {ore_key} 只新增 {gained} 件，需要 {need} 件"));
        }
        Ok(gained)
    }

    /// 按 `plan` 缺失的钨矿/铀矿清单在远外域执行开采并更新状态机。
    pub(crate) fn mine_far_ores(&mut self, plan: &mut VoyagePlan) -> Result<(), Stuck> {
        let missing = plan.missing_ores();
        for (ore, need) in missing {
            let gained = self.mine_far_ore(ore, need)?;
            match ore {
                FAR_ORE_TUNGSTEN => {
                    plan.record_ores(gained, 0);
                }
                FAR_ORE_URANIUM => {
                    plan.record_ores(0, gained);
                }
                _ => {}
            }
        }
        plan.record_ores(0, 0);
        Ok(())
    }

    /// 在矿石露头 `outcrop` 上按布局搭建外域钻机。
    #[allow(dead_code)]
    pub(crate) fn build_far_drill(
        &mut self,
        outcrop: BlockPos,
        depth: u32,
    ) -> Result<Vec<VoyagePlacement>, Stuck> {
        let layout = plan_drill_layout(outcrop);
        self.place_voyage_layout(&layout, depth)?;
        Ok(layout)
    }

    /// 在 `cargo_console` 处按布局搭建外域货运发射台。
    #[allow(dead_code)]
    pub(crate) fn build_far_cargo_port(
        &mut self,
        cargo_console: BlockPos,
        depth: u32,
    ) -> Result<Vec<VoyagePlacement>, Stuck> {
        let layout = plan_cargo_port_layout(cargo_console);
        self.place_voyage_layout(&layout, depth)?;
        Ok(layout)
    }
}
