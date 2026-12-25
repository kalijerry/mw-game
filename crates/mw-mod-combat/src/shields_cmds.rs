//! 护盾持久状态命令（`shield_set` / `shield_drop` / `shield_raise` / `shield_lower` / `shield_block` / `shield_value`）
//! 及带类型查询/结算入口，复用 `mw_combat::shield` 规则。

use super::*;
use crate::commands::num;

impl CombatSystem {
    /// 只读查询玩家当前护盾状态。
    pub fn shield_of(&self, player: u64) -> Option<&Shield> {
        self.state.shields.get(&player)
    }

    /// 用玩家已装备的护盾结算一次来袭伤害（含方向、消耗与耗尽自动收盾）。
    /// 未装备护盾返回 `None`。
    pub fn shield_block(
        &mut self,
        player: u64,
        dmg: u32,
        facing: (i32, i32),
        from: (i32, i32),
        now_ms: u64,
    ) -> Option<BlockOutcome> {
        let s = self.state.shields.get_mut(&player)?;
        Some(s.block(dmg, facing, from, now_ms))
    }

    /// 解析并执行护盾相关文本命令。
    pub(super) fn apply_shield(&mut self, words: &[&str]) -> Result<u32, String> {
        match words {
            ["shield_set", player, max] => {
                let player: u64 = num(player)?;
                let max: u32 = num(max)?;
                if max < BLOCK_COST {
                    return Err("护盾上限低于单次格挡消耗".into());
                }
                self.state.shields.insert(player, Shield::new(max));
                Ok(max)
            }
            ["shield_drop", player] => {
                let player: u64 = num(player)?;
                self.state.shields.remove(&player).ok_or("玩家未装备护盾")?;
                Ok(0)
            }
            ["shield_raise", player, now_ms] => {
                let (player, now_ms): (u64, u64) = (num(player)?, num(now_ms)?);
                let s = self
                    .state
                    .shields
                    .get_mut(&player)
                    .ok_or("玩家未装备护盾")?;
                s.raise(now_ms).map_err(|e| match e {
                    RaiseError::NeedsRelease => "护盾需松开后才能再次举起".to_string(),
                    RaiseError::Empty => "护盾能量不足".to_string(),
                })?;
                Ok(s.value_at(now_ms))
            }
            ["shield_lower", player, now_ms] => {
                let (player, now_ms): (u64, u64) = (num(player)?, num(now_ms)?);
                let s = self
                    .state
                    .shields
                    .get_mut(&player)
                    .ok_or("玩家未装备护盾")?;
                s.lower(now_ms);
                Ok(s.value_at(now_ms))
            }
            ["shield_block", player, dmg, fx, fz, ox, oz, now_ms] => {
                let (player, dmg, now_ms): (u64, u32, u64) =
                    (num(player)?, num(dmg)?, num(now_ms)?);
                let facing = (num::<i32>(fx)?, num::<i32>(fz)?);
                let from = (num::<i32>(ox)?, num::<i32>(oz)?);
                let s = self
                    .state
                    .shields
                    .get_mut(&player)
                    .ok_or("玩家未装备护盾")?;
                Ok(s.block(dmg, facing, from, now_ms).passed)
            }
            ["shield_value", player, now_ms] => {
                let (player, now_ms): (u64, u64) = (num(player)?, num(now_ms)?);
                let s = self.state.shields.get(&player).ok_or("玩家未装备护盾")?;
                Ok(s.value_at(now_ms))
            }
            _ => self.apply_trial(words),
        }
    }
}
