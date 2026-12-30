//! 跃迁门装料与首航流程（对齐 `crates/mw-endgame/src/warp_gate/voyage.rs` 与 `endgame:voyage`）。

use super::notice::{gate_row, victory_since};
use super::{EndgamePlan, SECTORS_EACH, STAR_CORE_FUEL, WARP_SECTORS};
use crate::bot::{Bot, Stuck};
use mw_packs::{parse_put, SitePage};
use mw_world::BlockPos;

/// 记录首航完成的任务标识。
pub const VOYAGE_QUEST: &str = "endgame:voyage";
/// 宿主通过 `network/src/authority/quest/gate.rs` 上报的远航信号键。
pub const VOYAGE_SIGNAL: &str = "gate:voyage";
/// 单趟首航消耗的星核燃料份数。
pub const VOYAGE_FUEL_REQUIRED: u32 = 1;
/// 单趟首航在五档供电下的耗时（毫秒）。
pub const VOYAGE_DURATION_MS: u64 = 60_000;
/// 0 级首航合同要带走的货（与 `mw_endgame::warp_gate::voyage::contract(0)` 一致）。
pub const VOYAGE_CONTRACT_0: &[(&str, u32)] = &[("plate_steel", 64), ("profile_aluminum", 32)];
/// 首航出发后最多等待的游戏秒数（含 60 秒航程与任务书拍子延迟）。
const VOYAGE_WAIT_SECS: u32 = 120;
/// 每件扇区装料前为已在工位上的扇区留出的游戏秒数。
const SECTOR_WAIT_SECS: u32 = 180;

fn gate_put_count(page: &SitePage, item: &str) -> Option<u32> {
    page.actions
        .iter()
        .filter_map(|action| parse_put(&action.key))
        .filter(|(key, _)| crate::rigs::strip_ns(key) == item)
        .map(|(_, count)| count)
        .max()
}

fn voyage_count(page: &SitePage) -> Result<u32, Stuck> {
    gate_row(page, "warp_voyage_done")
        .and_then(|count| count.parse().ok())
        .ok_or_else(|| "跃迁门页面没有首航次数，先确认门已点亮".into())
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum FirstVoyage {
    Load,
    Underway,
}

pub(super) fn first_voyage_state(
    rounds: &[u32],
    completed: u32,
    underway: bool,
) -> Result<FirstVoyage, Stuck> {
    let [baseline] = rounds else {
        return Err(format!("无法读取 {VOYAGE_QUEST} 的任务轮次"));
    };
    if *baseline > 0 {
        return Err(format!(
            "{VOYAGE_QUEST} 已有完成记录，无法用旧轮次验收新首航"
        ));
    }
    if completed > 0 {
        return Err(format!("此门已有 {completed} 趟回港记录，无法验收新首航"));
    }
    if underway {
        Ok(FirstVoyage::Underway)
    } else {
        Ok(FirstVoyage::Load)
    }
}

pub(super) fn first_voyage_finished(rounds: &[u32], returned: u32) -> bool {
    rounds == [1] && returned > 0
}

impl Bot {
    pub(super) fn complete_gate_run(&mut self) -> Result<EndgamePlan, Stuck> {
        let first = self.link.net.told.len();
        let plan = self.ignite_warp_gate(0, first)?;
        let voyage = self.run_first_gate_voyage(plan.gate_pos, 0);
        victory_since(&self.link.net.told, first)?;
        voyage.map_err(|why| format!("已收到跃迁门点火回执，首航中断：{why}"))?;
        Ok(plan)
    }

    pub(super) fn load_gate_sectors(
        &mut self,
        plan: &mut EndgamePlan,
        depth: u32,
    ) -> Result<(), Stuck> {
        for (index, sector) in WARP_SECTORS.into_iter().enumerate() {
            let mounted = self.gate_sector_progress(plan.gate_pos)?[index].0;
            let missing = SECTORS_EACH.saturating_sub(mounted);
            if missing != 0 {
                self.load_ignition_item(plan.gate_pos, sector, missing, depth)?;
            }
            for _ in 0..SECTORS_EACH {
                plan.load_sector(sector);
            }
        }
        Ok(())
    }

    pub(super) fn load_ignition_item(
        &mut self,
        gate: BlockPos,
        item: &str,
        needed: u32,
        depth: u32,
    ) -> Result<(), Stuck> {
        self.obtain(item, needed, depth + 1)?;
        self.face(gate)?;
        let mut remaining = needed;
        for _ in 0..SECTOR_WAIT_SECS {
            let page = self.gate_page(gate)?;
            if let Some(count) = gate_put_count(&page, item).filter(|&n| n > 0) {
                let count = count.min(remaining);
                self.press_gate_put(gate, item, count)?;
                remaining -= count;
                if remaining == 0 {
                    return Ok(());
                }
            } else {
                self.wait(1.0);
            }
        }
        let page = self.gate_page(gate)?;
        let state = gate_row(&page, "endgame_state").unwrap_or("未知");
        let sectors = gate_row(&page, "warp_sectors").unwrap_or("未知");
        let demand = gate_row(&page, "warp_demand").unwrap_or("未知");
        Err(format!(
            "跃迁门尚缺 {item} ×{remaining}，页面一直未开放投料（状态 {state}，已校准扇区 {sectors}，门页需电每秒 {demand}）"
        ))
    }

    fn press_gate_put(&mut self, gate: BlockPos, item: &str, count: u32) -> Result<(), Stuck> {
        let before = self.have(item);
        self.insert(gate, item, count)
            .map_err(|why| format!("跃迁门投料 {item} ×{count} 失败：{why}"))?;
        let moved = before.saturating_sub(self.have(item));
        if moved != count {
            return Err(format!(
                "跃迁门投料 {item} 请求 {count} 件，背包实际少了 {moved} 件"
            ));
        }
        Ok(())
    }

    /// 跃迁门点亮后按页面投料，核对该门新回港和 `endgame:voyage` 完成。
    pub fn run_first_gate_voyage(&mut self, gate: BlockPos, depth: u32) -> Result<(), Stuck> {
        let rounds = self.quest_rounds(&[VOYAGE_QUEST])?;
        self.face(gate)?;
        let page = self.gate_page(gate)?;
        let underway = gate_row(&page, "warp_voyage_step").is_some();
        let state = first_voyage_state(&rounds, voyage_count(&page)?, underway)?;
        let supplies = VOYAGE_CONTRACT_0
            .iter()
            .copied()
            .chain([(STAR_CORE_FUEL, VOYAGE_FUEL_REQUIRED)]);
        let mut missing_put = None;
        if state == FirstVoyage::Load {
            // 手动入口缺失时仍等一个航程，外接物流可能正在装船。
            missing_put = supplies
                .clone()
                .find(|&(item, count)| gate_put_count(&page, item).is_none_or(|n| n < count));
            if missing_put.is_none() {
                for (item, count) in supplies {
                    self.obtain(item, count, depth + 1)?;
                    self.face(gate)?;
                    let page = self.gate_page(gate)?;
                    if gate_row(&page, "warp_voyage_step").is_some() || voyage_count(&page)? > 0 {
                        break;
                    }
                    if gate_put_count(&page, item).is_none_or(|n| n < count) {
                        missing_put = Some((item, count));
                        break;
                    }
                    self.press_gate_put(gate, item, count)?;
                }
            }
        }
        for _ in 0..VOYAGE_WAIT_SECS {
            self.wait(1.0);
            let rounds = self.quest_rounds(&[VOYAGE_QUEST])?;
            if rounds.as_slice() == [1]
                && first_voyage_finished(&rounds, voyage_count(&self.gate_page(gate)?)?)
            {
                return Ok(());
            }
        }
        let page = self.gate_page(gate)?;
        let returned = voyage_count(&page)?;
        if returned > 0 {
            let rounds = self.quest_rounds(&[VOYAGE_QUEST])?;
            if first_voyage_finished(&rounds, returned) {
                return Ok(());
            }
            return Err(format!("跃迁门首航已回港，但 {VOYAGE_QUEST} 未记录完成"));
        }
        if let Some(status) = gate_row(&page, "warp_voyage_step") {
            return Err(format!(
                "首航等待 {VOYAGE_WAIT_SECS} 游戏秒仍未回港（航程 {status}）"
            ));
        }
        if let Some((item, count)) = missing_put {
            return Err(format!(
                "首航等待 {VOYAGE_WAIT_SECS} 游戏秒仍未出发，跃迁门页面缺少 {item} ×{count} 的投料入口"
            ));
        }
        Err(format!("首航等待 {VOYAGE_WAIT_SECS} 游戏秒仍未出发"))
    }
}
