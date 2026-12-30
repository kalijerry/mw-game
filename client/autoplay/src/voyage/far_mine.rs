//! 远外域采钨/铀以及外域钻机、货运发射台搭建步骤。

use super::{
    plan_cargo_port_layout, plan_drill_layout, VoyagePlacement, VoyagePlan, FAR_ORE_TUNGSTEN,
    FAR_ORE_URANIUM, FAR_TUNGSTEN_STOCK, VOYAGE_BEACON,
};
use crate::bot::{Bot, Stuck};
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord};

/// 信标旁的庇护范围。留出信标与服务端落点之间的高度差。
const BEACON_REACH: Coord = 6;
const FAR_DRY_SECONDS: f64 = 1200.0;

pub(super) fn corrected_to_beacon(
    from: BlockPos,
    to: BlockPos,
    beacon: BlockPos,
    corrected: bool,
) -> bool {
    let near = |p: BlockPos| {
        (p.x - beacon.x).abs() <= BEACON_REACH
            && (p.z - beacon.z).abs() <= BEACON_REACH
            && (p.y - beacon.y).abs() <= BEACON_REACH
    };
    corrected && !near(from) && near(to)
}

pub(super) fn check_tungsten_cargo(before: u32, cargo: u32, after: u32) -> Result<u32, Stuck> {
    if cargo < FAR_TUNGSTEN_STOCK.max(before) || after < cargo {
        return Err(format!(
            "已回主世界，钨矿回执不足（采前 {before}、返航前 {cargo}、返航后 {after}，需保留采前存量且至少持有 {FAR_TUNGSTEN_STOCK} 件）"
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

    /// 在远外域直接采矿，每个操作之间检查维度和信标落点。
    fn mine_far_ore(&mut self, ore: &str, need: u32, beacon: BlockPos) -> Result<u32, Stuck> {
        self.require_far_dimension("开采远外域矿石")?;
        let block = self
            .voyage_block_id(ore)
            .ok_or_else(|| format!("注册表中缺少远外域矿石方块 {ore}"))?;
        self.chasing.push(ore.to_owned());
        let mined = self.gather_far_ore(ore, block, need, beacon);
        self.chasing.pop();
        mined
    }

    fn gather_far_ore(
        &mut self,
        ore: &str,
        block: BlockId,
        need: u32,
        beacon: BlockPos,
    ) -> Result<u32, Stuck> {
        let before = self.have(ore);
        let mut progress = (before, self.diary.all.total());
        let mut failures = 0;
        loop {
            let had = self.have(ore);
            let gained = had.saturating_sub(before);
            if gained >= need {
                return Ok(gained);
            }
            if self.late() {
                return Err(format!(
                    "远外域采矿超过时限，还差 {} 件 {ore}",
                    need - gained
                ));
            }
            let now = self.diary.all.total();
            if had > progress.0 {
                progress = (had, now);
            }
            if now - progress.1 > FAR_DRY_SECONDS {
                return Err(format!("远外域很久没再拿到 {ore}"));
            }

            let checkpoint = (self.cell(), self.link.net.corrections);
            let tidied = self.tidy();
            self.check_far_mining_step(beacon, checkpoint)?;
            tidied?;
            if let Some(req) = self.game.registry().harvest(block) {
                let ready = self
                    .best_tool(req.kind)
                    .is_some_and(|(_, tool)| tool.tier >= req.min_tier);
                if !ready {
                    return Err(format!("远外域缺少开采 {ore} 的合用工具"));
                }
            }
            let checkpoint = (self.cell(), self.link.net.corrections);
            let Some(at) = self
                .sense
                .known(&self.game, block, self.feet(), 1)
                .first()
                .copied()
            else {
                let searched = self.search(block);
                self.check_far_mining_step(beacon, checkpoint)?;
                searched?;
                continue;
            };
            if self.by_lava(at) {
                self.sense.barred.insert([at.x, at.y, at.z]);
                continue;
            }

            let reached = self.reach(at);
            self.check_far_mining_step(beacon, checkpoint)?;
            let dug = reached.and_then(|()| {
                if self.game.block(at) != Some(block) {
                    return Err(format!("{at:?} 已不是 {ore}"));
                }
                self.break_cell(at)
            });
            self.check_far_mining_step(beacon, checkpoint)?;
            if let Err(error) = dug {
                self.sense.barred.insert([at.x, at.y, at.z]);
                failures += 1;
                if failures > 12 {
                    return Err(format!("多处 {ore} 都拿不到：{error}"));
                }
                continue;
            }
            self.sense
                .clues
                .entry(block)
                .or_default()
                .push([at.x, at.z]);
            self.pick_up(ore, had);
            self.check_far_mining_step(beacon, checkpoint)?;
        }
    }

    fn check_far_mining_step(
        &mut self,
        beacon: BlockPos,
        (from, corrections): (BlockPos, u64),
    ) -> Result<(), Stuck> {
        self.receive();
        if let Some(error) = &self.link.net.lost {
            return Err(format!("远外域采矿同步中断：{error}"));
        }
        self.require_far_dimension("继续采矿")?;
        if !self.game.remote_ready() {
            return Err("远外域采矿位置尚未同步".into());
        }
        let corrected = self.link.net.corrections != corrections;
        if corrected_to_beacon(from, self.cell(), beacon, corrected) {
            if super::block_matches_key(self.name(beacon), VOYAGE_BEACON) {
                return Err(format!("采矿途中位置被服务端拉回信标 {beacon:?} 附近"));
            }
            return Err(format!("采矿途中位置被服务端拉回，无法确认信标 {beacon:?}"));
        }
        Ok(())
    }

    /// 按计划开采缺失矿石并更新状态机。
    pub(super) fn mine_far_ores(
        &mut self,
        plan: &mut VoyagePlan,
        beacon: BlockPos,
    ) -> Result<(), Stuck> {
        for (ore, need) in plan.missing_ores() {
            let gained = self.mine_far_ore(ore, need, beacon)?;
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
