//! 免死传送护符的触发与冷却状态机（纯规则，世界坐标采用 64 位 `Coord`）。

use mw_coord::Coord;

/// 护符绑定的传送锚点坐标（固定 64 位世界格子坐标）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WardPos {
    /// X 坐标。
    pub x: Coord,
    /// Y 坐标。
    pub y: Coord,
    /// Z 坐标。
    pub z: Coord,
}

impl WardPos {
    /// 构造传送锚点坐标。
    pub const fn new(x: Coord, y: Coord, z: Coord) -> Self {
        Self { x, y, z }
    }
}

/// 免死传送护符当前状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathWardState {
    /// 就绪，可抵御一次致命伤害。
    Ready,
    /// 冷却中，在 `ready_at_ms` 时刻恢复就绪。
    Cooldown {
        /// 下次就绪时间戳（毫秒）。
        ready_at_ms: u64,
    },
    /// 充能已耗尽，需补充充能后才能再次生效。
    Depleted,
}

/// 护符触发后的结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WardTrigger {
    /// 护符保命后保留的生命值（至少为 1）。
    pub remaining_hp: u32,
    /// 护符指定的传送锚点；未绑定则返回 `None`。
    pub teleport_to: Option<WardPos>,
    /// 触发后的下次就绪时间戳（毫秒）。
    pub next_ready_at_ms: u64,
    /// 触发后剩余的充能次数。
    pub charges_left: u32,
}

/// 免死传送护符状态机。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeathWard {
    /// 当前剩余充能次数。
    pub charges: u32,
    /// 最大充能次数。
    pub max_charges: u32,
    /// 每次触发后的冷却时长（毫秒）。
    pub cooldown_ms: u64,
    /// 可选传送锚点。
    pub anchor: Option<WardPos>,
    /// 当前状态。
    pub state: DeathWardState,
}

impl DeathWard {
    /// 创建一枚满充能且就绪的免死传送护符。
    pub const fn new(max_charges: u32, cooldown_ms: u64, anchor: Option<WardPos>) -> Self {
        let state = if max_charges > 0 {
            DeathWardState::Ready
        } else {
            DeathWardState::Depleted
        };
        Self {
            charges: max_charges,
            max_charges,
            cooldown_ms,
            anchor,
            state,
        }
    }

    /// 按当前游戏时间推进冷却状态。
    pub fn tick(&mut self, now_ms: u64) {
        if let DeathWardState::Cooldown { ready_at_ms } = self.state {
            if now_ms >= ready_at_ms {
                self.state = if self.charges > 0 {
                    DeathWardState::Ready
                } else {
                    DeathWardState::Depleted
                };
            }
        }
    }

    /// 距离护符就绪还剩多少毫秒；已就绪或已耗尽时返回 `0`。
    pub const fn remaining_cooldown_ms(&self, now_ms: u64) -> u64 {
        match self.state {
            DeathWardState::Cooldown { ready_at_ms } => ready_at_ms.saturating_sub(now_ms),
            DeathWardState::Ready | DeathWardState::Depleted => 0,
        }
    }

    /// 判断本次伤害是否为致命伤害，并在就绪时触发免死与传送。
    pub fn try_prevent_lethal(
        &mut self,
        current_hp: u32,
        incoming_damage: u32,
        now_ms: u64,
        revive_hp: u32,
    ) -> Option<WardTrigger> {
        self.tick(now_ms);
        if current_hp == 0 || incoming_damage < current_hp {
            return None;
        }
        if self.state != DeathWardState::Ready || self.charges == 0 {
            return None;
        }
        self.charges -= 1;
        let next_ready_at_ms = now_ms.saturating_add(self.cooldown_ms);
        self.state = if self.charges == 0 {
            DeathWardState::Depleted
        } else {
            DeathWardState::Cooldown {
                ready_at_ms: next_ready_at_ms,
            }
        };
        Some(WardTrigger {
            remaining_hp: revive_hp.max(1),
            teleport_to: self.anchor,
            next_ready_at_ms,
            charges_left: self.charges,
        })
    }

    /// 为护符补充充能，并按当前时间刷新耗尽状态。
    pub fn recharge(&mut self, amount: u32, now_ms: u64) {
        self.tick(now_ms);
        self.charges = self.charges.saturating_add(amount).min(self.max_charges);
        if self.state == DeathWardState::Depleted && self.charges > 0 {
            self.state = DeathWardState::Ready;
        }
    }
}
