//! 工业主线信息时代 `库网下单`：摆一条最小库网线、写装配卡并下成一单自动合成。
//! 复用 `vault_order` 的摆线与下单动作；不强依赖轻量版任务前置，
//! 优先看任务书 `vault:o_first`，前置未齐时改为从刚新建的独立盘网取回成品核验。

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

impl Bot {
    /// 信息时代：备齐料、摆线、写卡下单，并确认任务书完成或成品已从新盘网产出。
    pub fn run_factory_first_order(&mut self) -> Result<(), Stuck> {
        let line = self.prepare_and_place_vault_line()?;
        let term = self.submit_order(line)?;
        self.wait_factory_order_done(term)
    }

    fn wait_factory_order_done(&mut self, term: BlockPos) -> Result<(), Stuck> {
        let had = self.have(PRODUCT.0);
        let want_qty = u32::try_from(PRODUCT.1).map_err(|e| e.to_string())?;
        let mut elapsed = 0;
        let mut last_err = None;
        while elapsed < ORDER_PATIENCE {
            self.wait(1.0);
            elapsed += 1;
            if self
                .quest_rounds(&[FACTORY_ORDER_QUEST])
                .is_ok_and(|rounds| rounds.first().copied().unwrap_or(0) > 0)
            {
                return Ok(());
            }
            if elapsed % TAKE_POLL_SECS == 0 || elapsed == ORDER_PATIENCE {
                let take = VaultOp::Take {
                    item: PRODUCT.0.into(),
                    qty: want_qty,
                };
                match self.vault_order(term, take) {
                    Ok(()) if self.have(PRODUCT.0) >= had + want_qty => return Ok(()),
                    Ok(()) => last_err = Some(format!("取回 {} 未满 {want_qty} 件", PRODUCT.0)),
                    Err(e) => last_err = Some(e),
                }
            }
        }
        let detail = last_err
            .map(|e| format!("（最后一次取回失败：{e}）"))
            .unwrap_or_default();
        Err(format!(
            "信息时代库网订单下了 {ORDER_PATIENCE} 秒仍未完成{detail}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{FACTORY_ORDER_QUEST, FACTORY_ORDER_SIGNAL};
    use serde_json::Value;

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
