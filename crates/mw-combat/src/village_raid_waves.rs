//! 村落劫掠波次敌方编成表与首领/兽类权重（纯常量、确定性）。

use serde::{Deserialize, Serialize};

/// 不祥之瓶与不祥征兆等级下限。
pub const MIN_OMEN_LEVEL: u8 = 1;
/// 不祥之瓶与不祥征兆等级上限。
pub const MAX_OMEN_LEVEL: u8 = 5;

/// 劫掠波次敌方兵种枚举。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RaiderArchetype {
    /// 弩手。
    Crossbowman,
    /// 斧手。
    Axeman,
    /// 巫术师。
    Hexer,
    /// 召唤师。
    Caller,
    /// 冲锋兽。
    Charger,
}

/// 单波中某类兵种的数量条目。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaidWaveMember {
    /// 敌方兵种。
    pub archetype: RaiderArchetype,
    /// 本波该兵种数量。
    pub count: u16,
}

/// 单波劫掠编成规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaidWaveSpec {
    /// 1-based 波次序号。
    pub wave_index: u8,
    /// 本波各兵种数量明细。
    pub members: &'static [RaidWaveMember],
    /// 首领级单位生成权重。
    pub boss_weight: u16,
    /// 兽类单位生成权重。
    pub beast_weight: u16,
}

impl RaidWaveSpec {
    /// 返回本波敌方总数量。
    pub fn total_enemies(&self) -> u32 {
        self.members
            .iter()
            .fold(0u32, |acc, m| acc.saturating_add(u32::from(m.count)))
    }
}

const fn m(archetype: RaiderArchetype, count: u16) -> RaidWaveMember {
    RaidWaveMember { archetype, count }
}

const WAVE_1: &[RaidWaveMember] = &[m(RaiderArchetype::Crossbowman, 4)];
const WAVE_2: &[RaidWaveMember] = &[
    m(RaiderArchetype::Crossbowman, 3),
    m(RaiderArchetype::Axeman, 2),
];
const WAVE_3: &[RaidWaveMember] = &[
    m(RaiderArchetype::Crossbowman, 3),
    m(RaiderArchetype::Axeman, 2),
    m(RaiderArchetype::Charger, 1),
];
const WAVE_4: &[RaidWaveMember] = &[
    m(RaiderArchetype::Crossbowman, 4),
    m(RaiderArchetype::Axeman, 2),
    m(RaiderArchetype::Hexer, 1),
];
const WAVE_5: &[RaidWaveMember] = &[
    m(RaiderArchetype::Crossbowman, 3),
    m(RaiderArchetype::Axeman, 2),
    m(RaiderArchetype::Hexer, 1),
    m(RaiderArchetype::Caller, 1),
];
const WAVE_6: &[RaidWaveMember] = &[
    m(RaiderArchetype::Crossbowman, 4),
    m(RaiderArchetype::Axeman, 3),
    m(RaiderArchetype::Hexer, 1),
    m(RaiderArchetype::Charger, 1),
];
const WAVE_7: &[RaidWaveMember] = &[
    m(RaiderArchetype::Crossbowman, 4),
    m(RaiderArchetype::Axeman, 3),
    m(RaiderArchetype::Hexer, 2),
    m(RaiderArchetype::Caller, 2),
    m(RaiderArchetype::Charger, 2),
];

/// 按不祥征兆等级（1–5）映射总波数：1–2 级 3 波，3–4 级 5 波，5 级 7 波。
pub const fn total_waves_for_omen(omen_level: u8) -> u8 {
    match omen_level {
        0..=2 => 3,
        3..=4 => 5,
        _ => 7,
    }
}

/// 将不祥征兆等级钳制在有效范围（1–5）。
pub(crate) const fn clamp_omen(omen_level: u8) -> u8 {
    if omen_level < MIN_OMEN_LEVEL {
        MIN_OMEN_LEVEL
    } else if omen_level > MAX_OMEN_LEVEL {
        MAX_OMEN_LEVEL
    } else {
        omen_level
    }
}

/// 查询指定征兆等级与 1-based 波次的编成表与首领/兽类权重。
pub const fn wave_spec_for(omen_level: u8, wave_index: u8) -> Option<RaidWaveSpec> {
    let total = total_waves_for_omen(omen_level);
    if wave_index == 0 || wave_index > total {
        return None;
    }
    let (members, base_boss, base_beast) = match wave_index {
        1 => (WAVE_1, 0, 0),
        2 => (WAVE_2, 0, 0),
        3 => (WAVE_3, 0, 200),
        4 => (WAVE_4, 100, 0),
        5 => (WAVE_5, 300, 100),
        6 => (WAVE_6, 200, 300),
        _ => (WAVE_7, 500, 500),
    };
    let scale = clamp_omen(omen_level) as u16;
    Some(RaidWaveSpec {
        wave_index,
        members,
        boss_weight: base_boss * scale,
        beast_weight: base_beast * scale,
    })
}
