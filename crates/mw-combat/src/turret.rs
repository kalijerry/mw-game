//! 基础守卫塔（一级与二级）的充能、索敌与定周期射击规则。

use mw_coord::Coord;

/// 基础守卫塔状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turret {
    pub(crate) tier: u8,
    pub(crate) energy: u32,
    pub(crate) capacity: u32,
    pub(crate) cooldown_ms: u64,
    pub(crate) status: TurretStatus,
}
/// 供守卫塔索敌的目标快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    /// 目标编号。
    pub id: u64,
    /// 目标世界格坐标。
    pub pos: [Coord; 3],
    /// 仅敌对生物为 `true`；宿主始终将玩家标记为 `false`。
    pub hostile: bool,
}
/// 守卫塔发出的一次射击记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    /// 被攻击目标编号。
    pub target: u64,
    /// 射击造成的伤害。
    pub damage: u32,
    /// 本次射击消耗的能量（使用缓冲时为 `0`）。
    pub energy: u32,
    /// 相对本次推进起点的偏移毫秒数。
    pub at_ms: u64,
}
/// 守卫塔运行状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurretStatus {
    /// 空闲待命。
    Idle,
    /// 正在开火。
    Firing,
    /// 能量不足无法发射。
    NoPower,
}
impl TurretStatus {
    /// 缺电时返回界面告警文案，其余状态返回 `None`。
    pub fn warning(self) -> Option<&'static str> {
        (self == Self::NoPower).then_some("守卫塔缺电")
    }
}
impl Turret {
    /// 新建指定等级（1 或 2）与储能上限的空电守卫塔。
    pub fn new(tier: u8, capacity: u32) -> Self {
        assert!(matches!(tier, 1 | 2), "invalid turret tier");
        Self {
            tier,
            capacity,
            energy: 0,
            cooldown_ms: 0,
            status: TurretStatus::Idle,
        }
    }
    /// 充入能量并返回实际充入量；达到单发耗能时退出缺电状态。
    pub fn charge(&mut self, units: u32) -> u32 {
        let added = units.min(self.capacity - self.energy);
        self.energy += added;
        if self.status == TurretStatus::NoPower && self.energy >= self.stats().2 {
            self.status = TurretStatus::Idle;
        }
        added
    }
    /// 返回当前储能。
    pub fn energy(&self) -> u32 {
        self.energy
    }
    /// 返回当前运行状态。
    pub fn status(&self) -> TurretStatus {
        self.status
    }
    fn stats(&self) -> (u32, u32, u32) {
        if self.tier == 1 {
            (16, 6, 200)
        } else {
            (24, 10, 400)
        }
    }

    /// 推进 `dt_ms` 毫秒并返回 `[0, dt_ms)` 内的射击事件（由调用方提供最新存活目标快照）。
    pub fn tick(&mut self, dt_ms: u64, pos: [Coord; 3], targets: &[Target]) -> Vec<Shot> {
        let mut shots = Vec::new();
        if dt_ms == 0 {
            return shots;
        }
        let (radius, damage, energy) = self.stats();
        let nearest = targets
            .iter()
            .filter(|t| t.hostile)
            .filter_map(|t| Some((crate::within(t.pos, pos, radius)?, t.id)))
            .min();
        let Some((_, target)) = nearest else {
            self.status = TurretStatus::Idle;
            self.cooldown_ms = self.cooldown_ms.saturating_sub(dt_ms);
            return shots;
        };
        let mut at_ms = self.cooldown_ms;
        while at_ms < dt_ms && self.energy >= energy {
            shots.push(Shot {
                target,
                damage,
                energy,
                at_ms,
            });
            self.energy -= energy;
            at_ms += 1000;
        }
        self.cooldown_ms = at_ms.saturating_sub(dt_ms);
        self.status = if self.energy < energy {
            TurretStatus::NoPower
        } else {
            TurretStatus::Firing
        };
        shots
    }
}
