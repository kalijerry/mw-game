//! 联机的近战节拍：请求到达服务端的间隔随网络抖动和丢包重传变化，不能按到达间隔卡冷却。
//!
//! 客户端报每一下的出手时刻。两下在本机本来就隔够了冷却，到得挨在一起也认；但服务端另记
//! 节拍，挤在一起最多透支 [`ATTACK_BUNCH_MS`]，长期平均仍是每个冷却周期至多一击，
//! 所以乱报时刻最多换来开头连打几下。

use super::driver::CombatHost;
use mw_combat::PLAYER_ATTACK_COOLDOWN_MS;

/// 一次挥击的请求最多可比节拍早到这么久。
pub const ATTACK_JITTER_MS: u64 = 150;
/// 出手时刻证明本来隔够了时，最多可比节拍早到这么久。
const ATTACK_BUNCH_MS: u64 = 1_000;

/// 一名玩家上一下的节拍。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Pace {
    /// 客户端报的出手时刻，0 是没报。
    at: u64,
    arrived: u64,
    /// 节拍上下一下该在什么时候。
    due: u64,
}

impl CombatHost {
    /// 为玩家 `player` 占下一拍攻击，`at` 是客户端的出手时刻（毫秒，0 是没报）。
    /// 放行时给出目标的受击无敌可以提前多久算过；太早返回 `None`。
    pub fn claim_attack_slot(&mut self, now_ms: u64, player: u64, at: u64) -> Option<u64> {
        let prev = self.kb.swing_pace.get(&player).copied();
        // 两下可能走不同连接，后出手的先到，所以只看相隔多久、不看先后。
        let apart = PLAYER_ATTACK_COOLDOWN_MS - ATTACK_JITTER_MS;
        let spaced = prev.filter(|p| at > 0 && p.at > 0 && at.abs_diff(p.at) >= apart);
        // 射箭等别处记下的出手同样要等冷却。
        let elsewhere = self.kb.player_attack_at.get(&player).copied();
        let elsewhere = elsewhere.filter(|&t| prev.is_none_or(|p| p.arrived != t));
        let due = prev
            .map_or(0, |p| p.due)
            .max(elsewhere.map_or(0, |t| t.saturating_add(PLAYER_ATTACK_COOLDOWN_MS)));
        let allowance = spaced.map_or(ATTACK_JITTER_MS, |_| ATTACK_BUNCH_MS);
        if now_ms.saturating_add(allowance) < due {
            return None;
        }
        // 到得比出手间隔密多少，上一下留下的受击无敌就提前多少算过。
        let early = spaced.map_or(0, |p| {
            PLAYER_ATTACK_COOLDOWN_MS.saturating_sub(now_ms.saturating_sub(p.arrived))
        });
        let pace = Pace {
            at,
            arrived: now_ms,
            due: due.max(now_ms) + PLAYER_ATTACK_COOLDOWN_MS,
        };
        self.kb.swing_pace.insert(player, pace);
        self.kb.player_attack_at.insert(player, now_ms);
        Some(early.max(ATTACK_JITTER_MS))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(host: &mut CombatHost, now: u64, at: u64) -> bool {
        host.claim_attack_slot(now, 7, at).is_some()
    }

    #[test]
    fn early_arrivals_pass_but_the_average_rate_does_not_rise() {
        let mut host = CombatHost::new(1);
        assert!(ok(&mut host, 1_000, 0));
        // 抖动让下一击早到了 100 毫秒。
        assert!(ok(&mut host, 1_300, 0));
        // 连发：节拍已排到 1800，现在到得太早。
        assert!(!ok(&mut host, 1_350, 0));
        let granted = (0..200u64)
            .filter(|i| ok(&mut host, 2_000 + i * 50, 0))
            .count() as u64;
        assert!(
            granted <= 10_000 / PLAYER_ATTACK_COOLDOWN_MS + 1,
            "{granted}"
        );
        assert!(
            host.claim_attack_slot(20_000, 8, 0).is_some(),
            "其他玩家不受影响"
        );
    }

    #[test]
    fn swings_bunched_on_the_way_pass_if_they_left_a_cooldown_apart() {
        let mut host = CombatHost::new(1);
        assert!(ok(&mut host, 5_000, 100));
        assert_eq!(host.claim_attack_slot(5_010, 7, 520), Some(390));
        assert!(ok(&mut host, 5_020, 940));
        // 本机就没隔够的照旧拒。
        assert!(!ok(&mut host, 5_030, 1_000));
    }

    #[test]
    fn a_later_swing_overtaking_an_earlier_one_does_not_cost_it() {
        let mut host = CombatHost::new(1);
        assert!(ok(&mut host, 5_000, 100));
        assert!(ok(&mut host, 5_300, 940));
        assert!(ok(&mut host, 5_310, 520));
    }

    #[test]
    fn made_up_times_buy_a_short_burst_and_nothing_more() {
        let mut host = CombatHost::new(1);
        let granted = (0..200u64)
            .filter(|i| ok(&mut host, 2_000 + i * 50, (i + 1) * 1_000))
            .count() as u64;
        let fair = 10_000 / PLAYER_ATTACK_COOLDOWN_MS;
        assert!(granted <= fair + 4, "{granted}");
    }
}
