//! 界核守卫（`base:sanctum_warden`）多阶段战斗、4 晶柱护盾减伤/回血与确定性攻击冷却状态机。

use crate::ids::{
    CRYSTAL_COUNT, WARDEN_MAX_HP, WARDEN_P1_COOLDOWN_MS, WARDEN_P1_DAMAGE, WARDEN_P1_WINDUP_MS,
    WARDEN_P2_COOLDOWN_MS, WARDEN_P2_DAMAGE, WARDEN_P2_WINDUP_MS, WARDEN_REGEN_HP,
    WARDEN_REGEN_INTERVAL_MS, WARDEN_SHIELD_REDUCTION_PCT,
};
use serde::{Deserialize, Serialize};

/// 4 根护盾晶柱全部存活时的位掩码。
pub const ALL_CRYSTALS_MASK: u8 = (1u8 << CRYSTAL_COUNT) - 1;

/// 界核守卫所处阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WardenPhase {
    /// 尚未激活。
    Idle,
    /// 一阶段（基础攻击节奏）。
    Phase1,
    /// 二阶段（破盾或半血后强化节奏与伤害）。
    Phase2,
    /// 已被击败。
    Defeated,
}

/// 界核守卫确定性攻击前摇与冷却状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackStage {
    /// 可立即发起下一次攻击。
    Ready,
    /// 攻击前摇中，到达 `ends_ms` 时释放 `damage`。
    WindingUp {
        /// 前摇结束游戏毫秒。
        ends_ms: u64,
        /// 此次攻击基础伤害。
        damage: u32,
    },
    /// 攻击后摇冷却中，到达 `ends_ms` 后回到 [`Self::Ready`]。
    Cooldown {
        /// 冷却结束游戏毫秒。
        ends_ms: u64,
    },
}

/// 界核守卫完整确定性状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WardenState {
    /// 当前生命值。
    pub hp: u32,
    /// 最大生命值（默认 [`WARDEN_MAX_HP`]）。
    pub max_hp: u32,
    /// 4 根晶柱存活掩码（低 4 位）。
    pub crystals_mask: u8,
    /// 当前战斗阶段。
    pub phase: WardenPhase,
    /// 攻击前摇与冷却状态。
    pub attack: AttackStage,
    /// 下一次晶柱回血触发的游戏毫秒。
    pub next_regen_ms: u64,
}

/// 单次推进 `advance` 产生的确定性效果。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WardenAction {
    /// 若本拍完成攻击前摇，则给出本次攻击伤害。
    pub attack_damage: u32,
    /// 本拍因存活晶柱而回复的生命值。
    pub healed_hp: u32,
}

/// 玩家攻击界核守卫后的结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HitOutcome {
    /// 实际扣除的生命值。
    pub applied_damage: u32,
    /// 结算时是否受晶柱护盾 75% 减伤。
    pub shielded: bool,
    /// 扣血后剩余生命值。
    pub remaining_hp: u32,
    /// 本击是否触发一阶段转二阶段。
    pub entered_phase2: bool,
    /// 本击是否击杀首领。
    pub defeated: bool,
    /// 本击是否首次应打开中央 `3×3` 归途星门。
    pub open_return_portal: bool,
}

/// 摧毁护盾晶柱后的结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrystalOutcome {
    /// 是否实际摧毁了一根此前存活的晶柱。
    pub destroyed: bool,
    /// 剩余存活晶柱数（`0..=4`）。
    pub remaining_crystals: u8,
    /// 是否因本次摧毁而彻底破盾。
    pub shield_broken: bool,
    /// 是否因破盾触发一阶段转二阶段。
    pub entered_phase2: bool,
}

impl Default for WardenState {
    fn default() -> Self {
        Self {
            hp: WARDEN_MAX_HP,
            max_hp: WARDEN_MAX_HP,
            crystals_mask: ALL_CRYSTALS_MASK,
            phase: WardenPhase::Idle,
            attack: AttackStage::Ready,
            next_regen_ms: WARDEN_REGEN_INTERVAL_MS,
        }
    }
}

/// 计算晶柱护盾减伤后的实际伤害：`max(1, (raw * 25 + 99) / 100)`。
pub fn shielded_damage(raw_damage: u32, shield_active: bool) -> u32 {
    if raw_damage == 0 {
        return 0;
    }
    if !shield_active {
        return raw_damage;
    }
    let keep_pct = u64::from(100 - WARDEN_SHIELD_REDUCTION_PCT);
    let reduced = (u64::from(raw_damage) * keep_pct).div_ceil(100);
    reduced.max(1) as u32
}

impl WardenState {
    /// 在指定游戏毫秒生成满血、4 晶柱全活并进入一阶段的界核守卫。
    pub fn spawn(now_ms: u64) -> Self {
        Self {
            hp: WARDEN_MAX_HP,
            max_hp: WARDEN_MAX_HP,
            crystals_mask: ALL_CRYSTALS_MASK,
            phase: WardenPhase::Phase1,
            attack: AttackStage::Ready,
            next_regen_ms: now_ms.saturating_add(WARDEN_REGEN_INTERVAL_MS),
        }
    }

    /// 校验存档反序列化后的结构不变量。
    pub fn is_valid(&self) -> bool {
        self.max_hp > 0
            && self.hp <= self.max_hp
            && (self.crystals_mask & !ALL_CRYSTALS_MASK) == 0
            && (self.phase != WardenPhase::Defeated || self.hp == 0)
    }

    /// 是否处于可交互、可推进的活跃战斗状态。
    pub fn is_active(&self) -> bool {
        matches!(self.phase, WardenPhase::Phase1 | WardenPhase::Phase2)
    }

    /// 晶柱护盾是否仍然生效。
    pub fn shield_active(&self) -> bool {
        self.crystals_mask != 0
    }

    /// 当前存活晶柱数量（`0..=4`）。
    pub fn crystals_alive(&self) -> u8 {
        (self.crystals_mask & ALL_CRYSTALS_MASK).count_ones() as u8
    }

    /// 按当前阶段返回首领追击移动速度（毫米/秒）。
    pub fn movement_speed_mm_s(&self) -> i64 {
        match self.phase {
            WardenPhase::Phase1 => 2_800,
            WardenPhase::Phase2 => 3_400,
            WardenPhase::Idle | WardenPhase::Defeated => 0,
        }
    }

    /// 摧毁指定编号（`0..4`）的晶柱；最后一枚摧毁时破盾并强化进入二阶段。
    pub fn destroy_crystal(&mut self, index: usize) -> CrystalOutcome {
        let before = self.crystals_mask;
        if index < CRYSTAL_COUNT && (before & (1u8 << index)) != 0 {
            self.crystals_mask &= !(1u8 << index);
            let shield_broken = self.crystals_mask == 0;
            // 破盾打断正在蓄力的一击，原定命中时刻起留出一次反击窗口。
            if let (true, AttackStage::WindingUp { ends_ms, .. }) = (shield_broken, self.attack) {
                self.attack = AttackStage::Cooldown {
                    ends_ms: ends_ms.saturating_add(WARDEN_P2_COOLDOWN_MS),
                };
            }
            let mut entered_phase2 = false;
            if shield_broken && self.phase == WardenPhase::Phase1 {
                self.phase = WardenPhase::Phase2;
                entered_phase2 = true;
            }
            CrystalOutcome {
                destroyed: true,
                remaining_crystals: self.crystals_alive(),
                shield_broken,
                entered_phase2,
            }
        } else {
            CrystalOutcome {
                destroyed: false,
                remaining_crystals: self.crystals_alive(),
                shield_broken: false,
                entered_phase2: false,
            }
        }
    }

    /// 结算一次对界核守卫的伤害输入（未激活或已击败时返回零伤害）。
    pub fn apply_hit(&mut self, raw_damage: u32) -> HitOutcome {
        if !self.is_active() {
            return HitOutcome {
                applied_damage: 0,
                shielded: false,
                remaining_hp: self.hp,
                entered_phase2: false,
                defeated: false,
                open_return_portal: false,
            };
        }
        let shielded = self.shield_active();
        let applied_damage = shielded_damage(raw_damage, shielded);
        self.hp = self.hp.saturating_sub(applied_damage);
        if self.hp == 0 {
            self.phase = WardenPhase::Defeated;
            self.attack = AttackStage::Ready;
            return HitOutcome {
                applied_damage,
                shielded,
                remaining_hp: 0,
                entered_phase2: false,
                defeated: true,
                open_return_portal: true,
            };
        }
        let mut entered_phase2 = false;
        if self.phase == WardenPhase::Phase1
            && (!self.shield_active() || self.hp.saturating_mul(2) <= self.max_hp)
        {
            self.phase = WardenPhase::Phase2;
            entered_phase2 = true;
        }
        HitOutcome {
            applied_damage,
            shielded,
            remaining_hp: self.hp,
            entered_phase2,
            defeated: false,
            open_return_portal: false,
        }
    }

    /// 按确定性游戏毫秒推进晶柱回血与攻击前摇/冷却（与调用切片频率无关）。
    pub fn advance(&mut self, now_ms: u64, target_in_range: bool) -> WardenAction {
        let mut action = WardenAction::default();
        if !self.is_active() {
            return action;
        }
        if self.shield_active() && now_ms >= self.next_regen_ms {
            let steps = (now_ms - self.next_regen_ms) / WARDEN_REGEN_INTERVAL_MS + 1;
            let room = u64::from(self.max_hp.saturating_sub(self.hp));
            let heal = steps.saturating_mul(u64::from(WARDEN_REGEN_HP)).min(room) as u32;
            self.hp += heal;
            action.healed_hp = heal;
            self.next_regen_ms = self
                .next_regen_ms
                .saturating_add(steps.saturating_mul(WARDEN_REGEN_INTERVAL_MS));
        }

        let (windup, cooldown, damage) = match self.phase {
            WardenPhase::Phase2 => (WARDEN_P2_WINDUP_MS, WARDEN_P2_COOLDOWN_MS, WARDEN_P2_DAMAGE),
            _ => (WARDEN_P1_WINDUP_MS, WARDEN_P1_COOLDOWN_MS, WARDEN_P1_DAMAGE),
        };
        match self.attack {
            AttackStage::Ready if target_in_range => {
                self.attack = AttackStage::WindingUp {
                    ends_ms: now_ms.saturating_add(windup),
                    damage,
                };
            }
            AttackStage::WindingUp {
                ends_ms,
                damage: pending,
            } if now_ms >= ends_ms => {
                action.attack_damage = pending;
                self.attack = AttackStage::Cooldown {
                    ends_ms: ends_ms.saturating_add(cooldown),
                };
            }
            AttackStage::Cooldown { ends_ms } if now_ms >= ends_ms => {
                self.attack = AttackStage::Ready;
            }
            _ => {}
        }
        action
    }
}
