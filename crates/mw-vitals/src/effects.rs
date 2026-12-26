//! 纯确定性定时状态效果容器。
//!
//! 仅依赖整数毫秒游戏时钟，不读取墙钟、不使用线程或 `unsafe`。
//! 宿主每拍调用 [`StatusEffects::tick`] 推进时长并按返回的 [`EffectTick`]
//! 结算再生回复与中毒伤害；战斗、火焰与跌落路径可调用纯辅助方法查询修正。

use std::collections::BTreeMap;

/// 支持的基础状态效果种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StatusKind {
    /// 防火：免疫火焰与熔岩伤害。
    FireResist,
    /// 再生：按周期恢复生命。
    Regeneration,
    /// 夜视：提升暗处可见度。
    NightVision,
    /// 中毒：按周期造成持续伤害（宿主通常保留 1 点生命）。
    Poison,
    /// 力量：提升近战攻击伤害。
    Strength,
    /// 缓降：减缓下落并免除跌落伤害。
    SlowFalling,
    /// 迅捷：提升移动速度。
    Speed,
    /// 水下呼吸：水下不消耗氧气。
    WaterBreathing,
}

impl StatusKind {
    /// 全部状态效果的固定枚举顺序。
    pub const ALL: [Self; 8] = [
        Self::FireResist,
        Self::Regeneration,
        Self::NightVision,
        Self::Poison,
        Self::Strength,
        Self::SlowFalling,
        Self::Speed,
        Self::WaterBreathing,
    ];

    /// 是否属于负面效果。
    pub const fn is_negative(self) -> bool {
        matches!(self, Self::Poison)
    }

    /// 网络与存档用的稳定编号。
    pub const fn code(self) -> u8 {
        match self {
            Self::FireResist => 1,
            Self::Regeneration => 2,
            Self::NightVision => 3,
            Self::Poison => 4,
            Self::Strength => 5,
            Self::SlowFalling => 6,
            Self::Speed => 7,
            Self::WaterBreathing => 8,
        }
    }

    /// [`Self::code`] 的逆映射；未知编号返回 `None`。
    pub const fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            1 => Self::FireResist,
            2 => Self::Regeneration,
            3 => Self::NightVision,
            4 => Self::Poison,
            5 => Self::Strength,
            6 => Self::SlowFalling,
            7 => Self::Speed,
            8 => Self::WaterBreathing,
            _ => return None,
        })
    }

    /// 周期性效果的触发间隔（毫秒）；非周期性效果返回 `None`。
    pub const fn periodic_interval_ms(self, amplifier: u8) -> Option<u64> {
        let shift = if amplifier > 5 { 5 } else { amplifier };
        let base = match self {
            Self::Regeneration => 2_500u64,
            Self::Poison => 1_250u64,
            _ => return None,
        };
        let interval = base >> shift;
        Some(if interval < 50 { 50 } else { interval })
    }
}

/// 单条生效中的状态效果记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActiveEffect {
    /// 效果种类。
    pub kind: StatusKind,
    /// 等级增幅：`0` 表示一级，`1` 表示二级，依此类推。
    pub amplifier: u8,
    /// 剩余持续时间（毫秒）。
    pub remaining_ms: u64,
    /// 周期性触发累计毫秒数。
    tick_acc_ms: u64,
}

impl ActiveEffect {
    /// 已累计的周期性触发毫秒数。
    pub const fn tick_acc_ms(&self) -> u64 {
        self.tick_acc_ms
    }
}

/// 单次 [`StatusEffects::tick`] 产生的结算建议与到期列表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EffectTick {
    /// 本拍再生建议回复的生命点数。
    pub heal: u32,
    /// 本拍中毒建议扣除的生命点数。
    pub poison_damage: u32,
    /// 本拍到期并已移除的效果列表。
    pub expired: Vec<StatusKind>,
}

/// 确定性定时状态效果容器。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatusEffects {
    active: BTreeMap<StatusKind, ActiveEffect>,
}

impl StatusEffects {
    /// 创建空的状态效果容器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 施加或刷新一种状态效果。
    ///
    /// - 时长为 `0` 时不生效并返回 `false`。
    /// - 新等级高于当前等级时覆盖等级与时长。
    /// - 等级相同时仅在时长更长时延长剩余时间，并保留周期累计进度。
    /// - 新等级低于当前等级时忽略并返回 `false`。
    pub fn apply(&mut self, kind: StatusKind, amplifier: u8, duration_ms: u64) -> bool {
        if duration_ms == 0 {
            return false;
        }
        match self.active.get_mut(&kind) {
            None => {
                self.active.insert(
                    kind,
                    ActiveEffect {
                        kind,
                        amplifier,
                        remaining_ms: duration_ms,
                        tick_acc_ms: 0,
                    },
                );
                true
            }
            Some(entry) if amplifier > entry.amplifier => {
                entry.amplifier = amplifier;
                entry.remaining_ms = duration_ms;
                entry.tick_acc_ms = 0;
                true
            }
            Some(entry) if amplifier == entry.amplifier && duration_ms > entry.remaining_ms => {
                entry.remaining_ms = duration_ms;
                true
            }
            Some(_) => false,
        }
    }

    /// 推进游戏时钟 `elapsed_ms` 毫秒，清理到期效果并返回再生/中毒跳变建议。
    pub fn tick(&mut self, elapsed_ms: u64) -> EffectTick {
        let mut out = EffectTick::default();
        if elapsed_ms == 0 {
            return out;
        }
        for (&kind, entry) in &mut self.active {
            let active_dt = elapsed_ms.min(entry.remaining_ms);
            if let Some(interval) = kind.periodic_interval_ms(entry.amplifier) {
                let total = entry.tick_acc_ms.saturating_add(active_dt);
                let triggers = (total / interval).min(u64::from(u32::MAX)) as u32;
                entry.tick_acc_ms = total % interval;
                match kind {
                    StatusKind::Regeneration => out.heal = out.heal.saturating_add(triggers),
                    StatusKind::Poison => {
                        out.poison_damage = out.poison_damage.saturating_add(triggers);
                    }
                    _ => {}
                }
            }
            entry.remaining_ms = entry.remaining_ms.saturating_sub(elapsed_ms);
            if entry.remaining_ms == 0 {
                out.expired.push(kind);
            }
        }
        for kind in &out.expired {
            self.active.remove(kind);
        }
        out
    }

    /// 清空全部状态效果。
    pub fn clear(&mut self) {
        self.active.clear();
    }

    /// 清除全部负面效果，返回实际清除数量。
    pub fn clear_negative(&mut self) -> usize {
        let before = self.active.len();
        self.active.retain(|kind, _| !kind.is_negative());
        before - self.active.len()
    }

    /// 移除指定效果并返回原记录。
    pub fn remove(&mut self, kind: StatusKind) -> Option<ActiveEffect> {
        self.active.remove(&kind)
    }

    /// 查询某效果当前是否生效。
    pub fn has(&self, kind: StatusKind) -> bool {
        self.active.contains_key(&kind)
    }

    /// 查询某效果当前的等级增幅。
    pub fn amplifier(&self, kind: StatusKind) -> Option<u8> {
        self.active.get(&kind).map(|e| e.amplifier)
    }

    /// 查询某效果剩余时长（毫秒），未生效返回 `0`。
    pub fn remaining_ms(&self, kind: StatusKind) -> u64 {
        self.active.get(&kind).map_or(0, |e| e.remaining_ms)
    }

    /// 当前生效效果数量。
    pub fn len(&self) -> usize {
        self.active.len()
    }

    /// 容器是否为空。
    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    /// 按确定性顺序遍历全部生效效果。
    pub fn iter(&self) -> impl Iterator<Item = &ActiveEffect> {
        self.active.values()
    }

    /// 力量效果提供的近战额外伤害（一级 +3，二级 +6，依此类推）。
    pub fn melee_bonus(&self) -> u32 {
        self.amplifier(StatusKind::Strength)
            .map_or(0, |amp| 3u32.saturating_mul(u32::from(amp) + 1))
    }

    /// 火焰/熔岩伤害倍率：防火生效时为 `0.0`，否则为 `1.0`。
    pub fn fire_damage_multiplier(&self) -> f32 {
        if self.has(StatusKind::FireResist) {
            0.0
        } else {
            1.0
        }
    }

    /// 是否因缓降效果而免除跌落伤害。
    pub fn fall_damage_negated(&self) -> bool {
        self.has(StatusKind::SlowFalling)
    }

    /// 迅捷效果提供的移速加成百分比（一级 +20%，二级 +40%，依此类推）。
    pub fn speed_percent(&self) -> u32 {
        self.amplifier(StatusKind::Speed)
            .map_or(0, |amp| 20u32.saturating_mul(u32::from(amp) + 1))
    }
}

#[cfg(test)]
mod tests;
