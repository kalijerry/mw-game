//! 信标 1–4 层金字塔增益、光柱染色混色与潮涌核心激活规则（纯整数、确定性）。
//!
//! 位置坐标统一使用 64 位 [`Coord`]；球形距离判定使用 `i128` 防止极值溢出。
//! 不读取墙钟、不自建线程；渲染、方块采样与联机同步由宿主负责接线。

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

/// 信标金字塔层数上限与覆盖半径参数（世界格）。
pub const BEACON_MAX_PYRAMID_LAYERS: u8 = 4;
pub const BEACON_BASE_RANGE: u64 = 20;
pub const BEACON_RANGE_PER_LAYER: u64 = 10;
/// 信标常驻增益刷新持续刻数参数（20 TPS）。
pub const BEACON_BUFF_BASE_DURATION_TICKS: u32 = 180;
pub const BEACON_BUFF_PER_LAYER_TICKS: u32 = 40;

/// 潮涌核心激活框块数阈值、半径步进与主动电击参数。
pub const CONDUIT_MIN_FRAME_BLOCKS: u8 = 16;
pub const CONDUIT_MAX_FRAME_BLOCKS: u8 = 42;
pub const CONDUIT_RADIUS_STEP_PER_7_BLOCKS: u64 = 16;
pub const CONDUIT_ATTACK_RANGE: u64 = 8;
pub const CONDUIT_ATTACK_DAMAGE: u32 = 4;
pub const CONDUIT_ATTACK_INTERVAL_TICKS: u32 = 40;

/// 纯整数 RGB 颜色（用于信标光柱混色）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
    };

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// 逐层计算光柱穿过染色玻璃后的混色 RGB（纯整数防溢出）。
/// 无玻璃为纯白；首层直接赋值；后续层取上一结果与新玻璃的整数均值。
pub fn mix_beam_color(glass_layers: &[RgbColor]) -> RgbColor {
    let mut iter = glass_layers.iter().copied();
    let Some(mut cur) = iter.next() else {
        return RgbColor::WHITE;
    };
    for next in iter {
        cur = RgbColor {
            r: ((u16::from(cur.r) + u16::from(next.r)) / 2) as u8,
            g: ((u16::from(cur.g) + u16::from(next.g)) / 2) as u8,
            b: ((u16::from(cur.b) + u16::from(next.b)) / 2) as u8,
        };
    }
    cur
}

/// 使用 64 位 `Coord` 与 `i128` 差值进行球形覆盖判定，避免极端坐标溢出。
pub fn within_sphere_coord(pos: [Coord; 3], center: [Coord; 3], radius: u64) -> bool {
    let r = u128::from(radius);
    let r_sq = r * r;
    let mut dist_sq: u128 = 0;
    for i in 0..3 {
        let abs_diff = (i128::from(pos[i]) - i128::from(center[i])).unsigned_abs();
        if abs_diff > r {
            return false;
        }
        let axis_sq = abs_diff * abs_diff;
        if axis_sq > r_sq - dist_sq {
            return false;
        }
        dist_sq += axis_sq;
    }
    true
}

/// 由上至下连续统计有效金字塔层数（1..=4），遇到首个未铺满层即停止。
pub const fn pyramid_valid_layers(layer_complete: [bool; 4]) -> u8 {
    let mut layers = 0u8;
    while (layers as usize) < 4 && layer_complete[layers as usize] {
        layers += 1;
    }
    layers
}

/// 返回第 `layer` 层（1..=4）金字塔所需的底座方块数：9 / 25 / 49 / 81。
pub const fn pyramid_required_blocks(layer: u8) -> Option<u16> {
    if layer >= 1 && layer <= BEACON_MAX_PYRAMID_LAYERS {
        let side = (layer as u16) * 2 + 1;
        Some(side * side)
    } else {
        None
    }
}

/// 按有效金字塔层数返回信标覆盖半径：20 / 30 / 40 / 50 格。
pub const fn beacon_range_for_layers(layers: u8) -> Option<u64> {
    if layers >= 1 && layers <= BEACON_MAX_PYRAMID_LAYERS {
        Some(BEACON_BASE_RANGE + (layers as u64 - 1) * BEACON_RANGE_PER_LAYER)
    } else {
        None
    }
}

/// 信标可选增益类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeaconPower {
    Speed,
    Haste,
    Resistance,
    JumpBoost,
    Strength,
    Regeneration,
}

impl BeaconPower {
    pub const fn required_layers(self) -> u8 {
        match self {
            Self::Speed | Self::Haste => 1,
            Self::Resistance | Self::JumpBoost => 2,
            Self::Strength => 3,
            Self::Regeneration => 4,
        }
    }

    pub const fn can_be_primary(self) -> bool {
        !matches!(self, Self::Regeneration)
    }
}

/// 玩家在信标面板选择的增益组合与实际发放的单项增益描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeaconSelection {
    pub primary: BeaconPower,
    pub secondary: Option<BeaconPower>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeaconActiveBuff {
    pub power: BeaconPower,
    pub level: u8,
    pub duration_ticks: u32,
}

/// 信标运行时评估状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeaconState {
    pub pos: [Coord; 3],
    pub valid_layers: u8,
    pub sky_clear: bool,
    pub beam_color: RgbColor,
    pub selection: Option<BeaconSelection>,
}

impl BeaconState {
    pub fn evaluate(
        pos: [Coord; 3],
        layer_complete: [bool; 4],
        sky_clear: bool,
        glass_layers: &[RgbColor],
        selection: Option<BeaconSelection>,
    ) -> Self {
        Self {
            pos,
            valid_layers: pyramid_valid_layers(layer_complete),
            sky_clear,
            beam_color: mix_beam_color(glass_layers),
            selection,
        }
    }

    pub const fn is_active(&self) -> bool {
        self.valid_layers >= 1 && self.sky_clear
    }

    pub const fn active_range(&self) -> Option<u64> {
        if self.is_active() {
            beacon_range_for_layers(self.valid_layers)
        } else {
            None
        }
    }

    pub fn affects_pos(&self, target: [Coord; 3]) -> bool {
        self.active_range()
            .is_some_and(|range| within_sphere_coord(target, self.pos, range))
    }

    /// 校验主/副增益合法性并返回实际发放的 `(主增益, 副增益)`。
    pub fn active_buffs(&self) -> (Option<BeaconActiveBuff>, Option<BeaconActiveBuff>) {
        let Some(sel) = self.selection.filter(|_| self.is_active()) else {
            return (None, None);
        };
        if !sel.primary.can_be_primary() || sel.primary.required_layers() > self.valid_layers {
            return (None, None);
        }
        let duration_ticks = BEACON_BUFF_BASE_DURATION_TICKS
            .saturating_add(u32::from(self.valid_layers) * BEACON_BUFF_PER_LAYER_TICKS);
        let mk = |power, level| {
            Some(BeaconActiveBuff {
                power,
                level,
                duration_ticks,
            })
        };
        if self.valid_layers == BEACON_MAX_PYRAMID_LAYERS {
            match sel.secondary {
                Some(BeaconPower::Regeneration) => {
                    return (mk(sel.primary, 1), mk(BeaconPower::Regeneration, 1));
                }
                Some(sec) if sec == sel.primary => return (mk(sel.primary, 2), None),
                _ => {}
            }
        }
        (mk(sel.primary, 1), None)
    }
}

/// 潮涌核心激活评估结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConduitStatus {
    pub active: bool,
    pub frame_blocks: u8,
    pub radius: u64,
    pub grants_water_breathing: bool,
    pub grants_night_vision: bool,
    pub grants_haste: bool,
    pub can_attack_hostiles: bool,
    pub attack_range: u64,
    pub attack_damage: u32,
}

/// 按是否浸水与海晶石激活框有效块数（16..=42）评估潮涌核心分级状态。
pub const fn evaluate_conduit(surrounded_by_water: bool, frame_blocks: u8) -> ConduitStatus {
    let clamped = if frame_blocks > CONDUIT_MAX_FRAME_BLOCKS {
        CONDUIT_MAX_FRAME_BLOCKS
    } else {
        frame_blocks
    };
    let active = surrounded_by_water && clamped >= CONDUIT_MIN_FRAME_BLOCKS;
    let can_attack_hostiles = active && clamped >= CONDUIT_MAX_FRAME_BLOCKS;
    ConduitStatus {
        active,
        frame_blocks: clamped,
        radius: if active {
            (clamped / 7) as u64 * CONDUIT_RADIUS_STEP_PER_7_BLOCKS
        } else {
            0
        },
        grants_water_breathing: active,
        grants_night_vision: active,
        grants_haste: active,
        can_attack_hostiles,
        attack_range: if can_attack_hostiles {
            CONDUIT_ATTACK_RANGE
        } else {
            0
        },
        attack_damage: if can_attack_hostiles {
            CONDUIT_ATTACK_DAMAGE
        } else {
            0
        },
    }
}

/// 判定目标位置是否处于潮涌核心的增益覆盖球体内。
pub fn conduit_affects_pos(
    status: &ConduitStatus,
    conduit_pos: [Coord; 3],
    target_pos: [Coord; 3],
) -> bool {
    status.active && within_sphere_coord(target_pos, conduit_pos, status.radius)
}

/// 判定满级潮涌核心是否可主动电击目标敌对生物。
pub fn conduit_can_attack_hostile(
    status: &ConduitStatus,
    conduit_pos: [Coord; 3],
    hostile_pos: [Coord; 3],
    hostile_wet: bool,
) -> bool {
    status.can_attack_hostiles
        && hostile_wet
        && within_sphere_coord(hostile_pos, conduit_pos, status.attack_range)
}
