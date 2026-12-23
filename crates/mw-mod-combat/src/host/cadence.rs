//! 联机的近战节拍：请求到达服务端的间隔随网络抖动，按节拍放行而不是按到达间隔卡冷却。

use super::driver::CombatHost;
use mw_combat::PLAYER_ATTACK_COOLDOWN_MS;

/// 一次挥击的请求最多可比节拍早到这么久。
pub const ATTACK_JITTER_MS: u64 = 150;

impl CombatHost {
    /// 为玩家 `player` 占下一拍攻击；早到超过 [`ATTACK_JITTER_MS`] 时返回 `false`。
    /// 记下的是节拍时刻而不是到达时刻，所以长期平均仍是每个冷却周期至多一击。
    pub fn claim_attack_slot(&mut self, now_ms: u64, player: u64) -> bool {
        let due = self
            .kb
            .player_attack_at
            .get(&player)
            .map_or(0, |&last| last.saturating_add(PLAYER_ATTACK_COOLDOWN_MS));
        if now_ms.saturating_add(ATTACK_JITTER_MS) < due {
            return false;
        }
        self.kb.player_attack_at.insert(player, due.max(now_ms));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn early_arrivals_pass_but_the_average_rate_does_not_rise() {
        let mut host = CombatHost::new(1);
        assert!(host.claim_attack_slot(1_000, 7));
        // 抖动让下一击早到了 100 毫秒。
        assert!(host.claim_attack_slot(1_300, 7));
        // 连发：节拍已排到 1400，再下一拍是 1800，现在到得太早。
        assert!(!host.claim_attack_slot(1_350, 7));
        let granted = (0..200u64)
            .filter(|i| host.claim_attack_slot(2_000 + i * 50, 7))
            .count() as u64;
        assert!(
            granted <= 10_000 / PLAYER_ATTACK_COOLDOWN_MS + 1,
            "{granted}"
        );
        assert!(host.claim_attack_slot(20_000, 8), "其他玩家不受影响");
    }
}
