//! 纯确定性定时状态效果容器。
//!
//! 仅依赖整数毫秒游戏时钟，不读取墙钟、不使用线程或 `unsafe`。
//! 宿主每拍调用 [`StatusEffects::tick`] 推进时长并按返回的 [`EffectTick`]
//! 结算再生、中毒、凋蚀、霜冻、饥饿与饱和；战斗、移速、挖掘、火焰与跌落路径可调用纯辅助方法查询修正。

pub use crate::effects_kind::StatusKind;
use std::collections::BTreeMap;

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
    /// 从存档或网络恢复单条记录。
    pub const fn new(kind: StatusKind, amplifier: u8, remaining_ms: u64, tick_acc_ms: u64) -> Self {
        Self {
            kind,
            amplifier,
            remaining_ms,
            tick_acc_ms,
        }
    }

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
    /// 本拍中毒建议扣除的生命点数（通常保留 1 点生命）。
    pub poison_damage: u32,
    /// 本拍凋蚀建议扣除的生命点数（可致死）。
    pub wither_damage: u32,
    /// 本拍霜冻建议扣除的寒伤点数。
    pub frost_damage: u32,
    /// 本拍饥饿效果触发的额外消耗次数。
    pub hunger_drain: u32,
    /// 本拍饱和效果建议回复的饱食点数。
    pub saturation_gain: u32,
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

    /// 直接写入已解码的效果记录（忽略 `remaining_ms == 0` 或瞬间效果）。
    pub fn insert_raw(&mut self, entry: ActiveEffect) -> bool {
        if entry.remaining_ms == 0 || entry.kind.is_instant() {
            return false;
        }
        self.active.insert(entry.kind, entry);
        true
    }

    /// 计算瞬间效果（瞬间治疗 / 瞬间伤害）的整数生命变化量（正为回复，负为伤害）。
    pub const fn instant_health_delta(kind: StatusKind, amplifier: u8) -> i32 {
        let shift = if amplifier > 4 { 4 } else { amplifier };
        match kind {
            StatusKind::InstantHealth => (4i32) << shift,
            StatusKind::InstantDamage => -((6i32) << shift),
            _ => 0,
        }
    }

    /// 施加或刷新一种状态效果。
    ///
    /// - 瞬间效果或时长为 `0` 时不入持续槽并返回 `false`。
    /// - 新等级高于当前等级时覆盖等级与时长。
    /// - 等级相同时仅在时长更长时延长剩余时间，并保留周期累计进度。
    /// - 新等级低于当前等级时忽略并返回 `false`。
    pub fn apply(&mut self, kind: StatusKind, amplifier: u8, duration_ms: u64) -> bool {
        if duration_ms == 0 || kind.is_instant() {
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

    /// 推进游戏时钟 `elapsed_ms` 毫秒，清理到期效果并返回周期性跳变建议。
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
                    StatusKind::Wither => {
                        out.wither_damage = out.wither_damage.saturating_add(triggers);
                    }
                    StatusKind::Frostbite => {
                        out.frost_damage = out.frost_damage.saturating_add(triggers);
                    }
                    StatusKind::Hunger => {
                        out.hunger_drain = out.hunger_drain.saturating_add(triggers);
                    }
                    StatusKind::Saturation => {
                        out.saturation_gain = out.saturation_gain.saturating_add(triggers);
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
}

#[cfg(test)]
mod tests;
