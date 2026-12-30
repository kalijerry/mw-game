//! 特色兵器协同结算状态机（纯整数/确定性，零墙钟、零线程）。
//!
//! 整合重锤、风弹、三叉戟、长矛、冰球、弩烟花与不死图腾的独立冷却表，
//! 并处理致命伤优先级、风弹升空接重锤坠击链路、冰球减速接长矛冲锋协同。

use mw_coord::Coord;

use crate::tactical_mace::*;
use crate::tactical_polearm::*;
use crate::tactical_proj::*;
use crate::tactical_totem::*;

/// 各兵器默认冷却与协同窗口常量（20TPS 游戏刻）。
pub const WIND_CHARGE_COOLDOWN_TICKS: u32 = 10;
pub const MACE_SMASH_COOLDOWN_TICKS: u32 = 16;
pub const TRIDENT_THROW_COOLDOWN_TICKS: u32 = 12;
pub const ICE_BALL_COOLDOWN_TICKS: u32 = 8;
pub const CROSSBOW_FIREWORK_COOLDOWN_TICKS: u32 = 10;
pub const WIND_LAUNCH_WINDOW_TICKS: u32 = 40;
/// 风弹升空链路额外折算的坠落高度（毫米，1 格）。
pub const WIND_MACE_SYNERGY_BONUS_MM: u64 = 1_000;
/// 目标处于冰球减速/霜冻状态时，长矛冲锋的协同增伤（千分比，25%）。
pub const ICE_SPEAR_SYNERGY_BONUS_PERMILLE: u16 = 250;

/// 特色兵器与战术道具槽位标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TacticalSlot {
    Mace,
    WindCharge,
    Trident,
    Spear,
    IceBall,
    FireworkCrossbow,
    Totem,
}

impl TacticalSlot {
    pub const ALL: [Self; 7] = [
        Self::Mace,
        Self::WindCharge,
        Self::Trident,
        Self::Spear,
        Self::IceBall,
        Self::FireworkCrossbow,
        Self::Totem,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }
}

/// 各兵器独立的冷却表（单位：游戏刻）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TacticalCooldowns {
    remaining_ticks: [u32; 7],
}

impl TacticalCooldowns {
    pub const fn new() -> Self {
        Self {
            remaining_ticks: [0; 7],
        }
    }
    pub const fn remaining(&self, slot: TacticalSlot) -> u32 {
        self.remaining_ticks[slot.index()]
    }
    pub const fn is_ready(&self, slot: TacticalSlot) -> bool {
        self.remaining(slot) == 0
    }
    pub fn set(&mut self, slot: TacticalSlot, ticks: u32) {
        self.remaining_ticks[slot.index()] = ticks;
    }
    pub fn advance_ticks(&mut self, ticks_delta: u32) {
        for cd in &mut self.remaining_ticks {
            *cd = cd.saturating_sub(ticks_delta);
        }
    }
}

/// 一次受击结算输入（用于优先级判定）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IncomingHit {
    pub current_hp: u32,
    pub incoming_damage: u32,
    pub main_hand_has_totem: bool,
    pub off_hand_has_totem: bool,
    pub allow_totem: bool,
    pub fall_negated_by_smash: bool,
}

/// 一次受击结算结果（按优先级互斥）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefenseOutcome {
    NegatedBySmash,
    SavedByTotem(TotemOutcome),
    Damaged { remaining_hp: u32, fatal: bool },
}

/// 特色兵器协同结算状态机。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TacticalLoadout {
    pub cooldowns: TacticalCooldowns,
    pub trident_state: TridentState,
    pub crossbow_state: CrossbowChargeState,
    pub wind_launch_window_ticks: u32,
    pub target_slow_ticks: u32,
    pub target_freeze_ticks: u32,
}

impl Default for TacticalLoadout {
    fn default() -> Self {
        Self::new()
    }
}

impl TacticalLoadout {
    pub const fn new() -> Self {
        Self {
            cooldowns: TacticalCooldowns::new(),
            trident_state: TridentState::Idle,
            crossbow_state: CrossbowChargeState::Unloaded,
            wind_launch_window_ticks: 0,
            target_slow_ticks: 0,
            target_freeze_ticks: 0,
        }
    }

    /// 按游戏刻推进全部独立冷却与协同状态窗口。
    pub fn advance_ticks(&mut self, ticks_delta: u32) {
        self.cooldowns.advance_ticks(ticks_delta);
        self.wind_launch_window_ticks = self.wind_launch_window_ticks.saturating_sub(ticks_delta);
        self.target_slow_ticks = self.target_slow_ticks.saturating_sub(ticks_delta);
        self.target_freeze_ticks = self.target_freeze_ticks.saturating_sub(ticks_delta);
    }

    /// 按优先级结算一次受击：重锤免坠伤 > 不死图腾免死 > 常规扣血。
    pub fn resolve_incoming_hit(&self, hit: IncomingHit) -> DefenseOutcome {
        if hit.fall_negated_by_smash {
            return DefenseOutcome::NegatedBySmash;
        }
        if self.cooldowns.is_ready(TacticalSlot::Totem) {
            if let Some(outcome) = try_trigger_totem(
                hit.current_hp,
                hit.incoming_damage,
                hit.main_hand_has_totem,
                hit.off_hand_has_totem,
                hit.allow_totem,
            ) {
                return DefenseOutcome::SavedByTotem(outcome);
            }
        }
        let remaining_hp = hit.current_hp.saturating_sub(hit.incoming_damage);
        DefenseOutcome::Damaged {
            remaining_hp,
            fatal: remaining_hp == 0,
        }
    }

    /// 触发风弹自身升空机动；冷却中返回 `None`，向上推力开启重锤协同窗口。
    pub fn trigger_wind_charge(
        &mut self,
        center_mm: [Coord; 3],
        caster_mm: [Coord; 3],
        resistance_permille: u16,
    ) -> Option<[i32; 3]> {
        if !self.cooldowns.is_ready(TacticalSlot::WindCharge) {
            return None;
        }
        let impulse = wind_charge_impulse(center_mm, caster_mm, true, resistance_permille);
        self.cooldowns
            .set(TacticalSlot::WindCharge, WIND_CHARGE_COOLDOWN_TICKS);
        if impulse[1] > 0 {
            self.wind_launch_window_ticks = WIND_LAUNCH_WINDOW_TICKS;
        }
        Some(impulse)
    }

    /// 结算重锤攻击（衔接风弹升空窗口）；返回 `(结算结果, 是否触发风弹链路)`。
    pub fn resolve_chained_mace_smash(
        &mut self,
        mut input: MaceSmashInput,
    ) -> Option<(MaceSmashOutcome, bool)> {
        if !self.cooldowns.is_ready(TacticalSlot::Mace) {
            return None;
        }
        let wind_chained = self.wind_launch_window_ticks > 0 && input.hit_target;
        if wind_chained {
            input.fall_mm = input.fall_mm.saturating_add(WIND_MACE_SYNERGY_BONUS_MM);
        }
        let outcome = resolve_mace_smash(input);
        if outcome.smashed {
            self.cooldowns
                .set(TacticalSlot::Mace, MACE_SMASH_COOLDOWN_TICKS);
            self.wind_launch_window_ticks = 0;
        }
        Some((outcome, wind_chained))
    }

    /// 触发冰球命中；冷却中或参数非法返回 `None`，命中刷新目标减速/霜冻计时。
    pub fn trigger_ice_ball(
        &mut self,
        hit_target: bool,
        target_on_fire: bool,
        power_scale: f32,
    ) -> Option<IceBallImpactOutcome> {
        if !self.cooldowns.is_ready(TacticalSlot::IceBall) {
            return None;
        }
        let outcome = resolve_ice_ball_impact(hit_target, target_on_fire, power_scale)?;
        self.cooldowns
            .set(TacticalSlot::IceBall, ICE_BALL_COOLDOWN_TICKS);
        self.target_slow_ticks = self.target_slow_ticks.max(outcome.slow_ticks);
        self.target_freeze_ticks = self.target_freeze_ticks.max(outcome.freeze_ticks);
        Some(outcome)
    }

    /// 结算长矛出手（读取内部冷却并判定冰球减速/霜冻冲锋协同）。
    pub fn resolve_synergized_spear_charge(
        &mut self,
        mut input: SpearChargeInput,
    ) -> (SpearChargeOutcome, bool) {
        input.cooldown_remaining_ticks = self.cooldowns.remaining(TacticalSlot::Spear);
        let mut outcome = resolve_spear_charge(input);
        let ice_synergy = outcome.charged
            && input.hit_target
            && (self.target_slow_ticks > 0 || self.target_freeze_ticks > 0);
        if ice_synergy {
            let mult = u64::from(FULL_PERMILLE.saturating_add(ICE_SPEAR_SYNERGY_BONUS_PERMILLE));
            outcome.damage = (u64::from(outcome.damage) * mult / u64::from(FULL_PERMILLE))
                .min(u64::from(u32::MAX)) as u32;
        }
        self.cooldowns
            .set(TacticalSlot::Spear, outcome.next_cooldown_ticks);
        (outcome, ice_synergy)
    }
    pub fn step_trident_charge(&mut self, ticks_delta: u32) -> TridentState {
        self.trident_state = trident_step_charge(self.trident_state, ticks_delta);
        self.trident_state
    }
    pub fn release_trident(&mut self, in_water: bool) -> Option<TridentState> {
        if !self.cooldowns.is_ready(TacticalSlot::Trident) {
            return None;
        }
        let next = trident_release(self.trident_state, in_water)?;
        self.trident_state = next;
        self.cooldowns
            .set(TacticalSlot::Trident, TRIDENT_THROW_COOLDOWN_TICKS);
        Some(next)
    }
    pub fn advance_trident_return(&mut self, loyalty_level: u8) -> TridentState {
        self.trident_state = trident_advance_return(self.trident_state, loyalty_level);
        self.trident_state
    }
    pub fn resolve_trident_hit(&self, input: TridentImpactInput) -> Option<TridentImpactOutcome> {
        resolve_trident_impact(input)
    }
    pub fn advance_crossbow(
        &mut self,
        dt: u32,
        offhand: bool,
        stars: u8,
        pierce: u8,
        multi: bool,
    ) -> CrossbowChargeState {
        self.crossbow_state =
            advance_crossbow_charge(self.crossbow_state, dt, offhand, stars, pierce, multi);
        self.crossbow_state
    }

    pub fn fire_crossbow_firework(
        &mut self,
        center_mm: [Coord; 3],
        target_mm: [Coord; 3],
        hit_solid: bool,
    ) -> Option<FireworkBlastOutcome> {
        if !self.cooldowns.is_ready(TacticalSlot::FireworkCrossbow) {
            return None;
        }
        let outcome =
            resolve_firework_impact(self.crossbow_state, center_mm, target_mm, hit_solid)?;
        self.cooldowns.set(
            TacticalSlot::FireworkCrossbow,
            CROSSBOW_FIREWORK_COOLDOWN_TICKS,
        );
        if outcome.remaining_pierce == 0 {
            self.crossbow_state = CrossbowChargeState::Unloaded;
        }
        Some(outcome)
    }
}
