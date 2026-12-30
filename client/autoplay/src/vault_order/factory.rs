//! 工业主线信息时代 `库网下单`：摆一条最小库网线、写装配卡并下成一单自动合成。
//! 优先看任务书 `vault:o_first` 是否新增完成轮次，也可用本次摆设的库网终端取回成品核验。

use super::{ORDER_PATIENCE, PRODUCT};
use crate::bot::{Bot, Stuck};
use mw_net::VaultOp;
use mw_world::BlockPos;

/// 完整版中记录第一张自动合成订单完成的任务标识。
pub const FACTORY_ORDER_QUEST: &str = "vault:o_first";
/// 完整版库网下单任务等待的信号键。
pub const FACTORY_ORDER_SIGNAL: &str = "vault:order_done";
/// 每次尝试从终端取回成品之间的等待秒数，避免频繁转向和发包。
const TAKE_POLL_SECS: u32 = 3;

fn quest_round_advanced(before: &Result<u32, Stuck>, current: &Result<u32, Stuck>) -> bool {
    matches!((before, current), (Ok(before), Ok(current)) if current > before)
}

impl Bot {
    /// 信息时代：备齐料、摆线、写卡下单，并确认本次任务进展或成品交付。
    pub fn run_factory_first_order(&mut self) -> Result<(), Stuck> {
        let line = self
            .prepare_and_place_vault_line()
            .map_err(|e| format!("信息时代库网备料或摆线失败：{e}"))?;
        let quest_before = self.factory_order_round();
        let term = self
            .submit_order(line)
            .map_err(|e| format!("信息时代库网订单提交失败：{e}"))?;
        self.wait_factory_order_done(term, quest_before)
    }

    fn factory_order_round(&mut self) -> Result<u32, Stuck> {
        self.quest_rounds(&[FACTORY_ORDER_QUEST])?
            .first()
            .copied()
            .ok_or_else(|| format!("任务快照缺少 {FACTORY_ORDER_QUEST} 的轮次"))
    }

    fn wait_factory_order_done(
        &mut self,
        term: BlockPos,
        quest_before: Result<u32, Stuck>,
    ) -> Result<(), Stuck> {
        let want_qty = u32::try_from(PRODUCT.1).map_err(|e| e.to_string())?;
        let mut quest_now = quest_before.clone();
        let mut take_before = None;
        let mut take_detail = String::new();

        for elapsed in 1..=ORDER_PATIENCE {
            self.wait(1.0);
            if quest_before.is_ok() {
                quest_now = self.factory_order_round();
                if quest_round_advanced(&quest_before, &quest_now) {
                    return Ok(());
                }
            }

            if take_before.is_none() && (elapsed % TAKE_POLL_SECS == 0 || elapsed == ORDER_PATIENCE)
            {
                let before = self.have(PRODUCT.0);
                let take = VaultOp::Take {
                    item: PRODUCT.0.into(),
                    qty: want_qty,
                };
                match self.vault_order(term, take) {
                    Ok(()) => take_before = Some(before),
                    Err(e) => take_detail = format!("最后一次取货失败：{e}"),
                }
            }
            // 取货已有成功回执时，只等背包同步，避免再次取货。
            if let Some(before) = take_before {
                let received = self.have(PRODUCT.0).saturating_sub(before);
                if received >= want_qty {
                    return Ok(());
                }
                take_detail = format!(
                    "取货已确认，背包只新增 {received}/{want_qty} 件 {}",
                    PRODUCT.0
                );
            }
        }

        let quest_detail = match (quest_before, quest_now) {
            (Ok(before), Ok(now)) => format!("{FACTORY_ORDER_QUEST} 轮次 {before} → {now}"),
            (Ok(before), Err(e)) => {
                format!("{FACTORY_ORDER_QUEST} 提交前为 {before} 轮，当前轮次读取失败：{e}")
            }
            (Err(e), _) => format!("{FACTORY_ORDER_QUEST} 提交前轮次读取失败：{e}"),
        };
        let (x, y, z) = (term.x, term.y, term.z);
        Err(format!(
            "信息时代库网终端 ({x}, {y}, {z}) 已接受订单，但等待 {ORDER_PATIENCE} 轮仍未确认完工。{quest_detail}。{take_detail}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{quest_round_advanced, FACTORY_ORDER_QUEST, FACTORY_ORDER_SIGNAL};
    use serde_json::Value;

    #[test]
    fn factory_order_requires_a_new_quest_round() {
        assert!(!quest_round_advanced(&Ok(3), &Ok(3)));
        assert!(quest_round_advanced(&Ok(3), &Ok(4)));
        assert!(!quest_round_advanced(&Err("快照不可用".into()), &Ok(4)));
        assert!(!quest_round_advanced(&Ok(3), &Err("快照不可用".into())));
    }

    #[test]
    fn full_edition_has_vault_first_order_quest_with_signal() {
        let raw = include_str!("../../../../crates/mw-packs/data/quests/vault/06-info-order.json");
        let layer: Value = serde_json::from_str(raw).expect("06-info-order.json 应能解析");
        let quest = layer["quests"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|q| q["id"] == FACTORY_ORDER_QUEST)
            .expect("完整版库网任务章应包含 vault:o_first");
        let has_signal = quest["tasks"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|t| t["type"] == "signal" && t["key"] == FACTORY_ORDER_SIGNAL);
        assert!(
            has_signal,
            "{FACTORY_ORDER_QUEST} 应监听 {FACTORY_ORDER_SIGNAL}"
        );
    }
}
