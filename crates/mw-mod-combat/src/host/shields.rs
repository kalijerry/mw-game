//! 玩家战斗护盾的宿主接口，复用 `mw_mod_combat` 命令与 `combat_state` v4 存档。

use super::driver::CombatHost;
use mw_combat::{BlockOutcome, Shield};
use mw_runtime::System;

impl CombatHost {
    /// 只读查询玩家当前护盾。
    pub fn shield_of(&self, key: u64) -> Option<&Shield> {
        self.sys.shield_of(key)
    }

    /// 为玩家装备或重置护盾上限；上限低于单次格挡消耗时返回错误。
    pub fn shield_set(&mut self, now_ms: u64, key: u64, max: u32) -> Result<(), String> {
        let cmd = format!("shield_set {key} {max}");
        self.sys.command(now_ms, cmd.as_bytes()).map(|_| ())
    }

    /// 卸下玩家护盾；未装备时返回 `false`。
    pub fn shield_drop(&mut self, now_ms: u64, key: u64) -> bool {
        let cmd = format!("shield_drop {key}");
        self.sys.command(now_ms, cmd.as_bytes()).is_ok()
    }

    /// 举起玩家护盾；返回当前能量值，需松开或能量不足时返回错误。
    pub fn shield_raise(&mut self, now_ms: u64, key: u64) -> Result<u32, String> {
        let cmd = format!("shield_raise {key} {now_ms}");
        let out = self.sys.command(now_ms, cmd.as_bytes())?;
        let bytes: [u8; 4] = out
            .get(..4)
            .and_then(|b| b.try_into().ok())
            .ok_or_else(|| "护盾返回值长度无效".to_owned())?;
        Ok(u32::from_le_bytes(bytes))
    }

    /// 放下玩家护盾；未装备时返回 `None`，否则返回当前能量值。
    pub fn shield_lower(&mut self, now_ms: u64, key: u64) -> Option<u32> {
        let cmd = format!("shield_lower {key} {now_ms}");
        self.send_n(now_ms, &cmd)
    }

    /// 用玩家已装备的护盾结算一次来袭伤害；未装备时返回 `None`。
    pub fn shield_block(
        &mut self,
        key: u64,
        dmg: u32,
        facing: (i32, i32),
        from: (i32, i32),
        now_ms: u64,
    ) -> Option<BlockOutcome> {
        self.sys.shield_block(key, dmg, facing, from, now_ms)
    }

    /// 生成供状态同步下发的单行文本：`shield <当前能量> <上限> <举盾0|1> <需松开0|1>`。
    pub fn shield_status_line(&self, key: u64, now_ms: u64) -> Option<String> {
        let s = self.sys.shield_of(key)?;
        Some(format!(
            "shield {} {} {} {}",
            s.value_at(now_ms),
            s.max(),
            u8::from(s.is_raised()),
            u8::from(s.needs_release()),
        ))
    }
}
