//! 海战视听表现宿主：消费舰炮快照变化、`ArmorFxCue`/`ArmorFxKind` 与舱室进水状态，
//! 产出炮口火光与烟、装甲火花/焦烟/断缝爆裂、舰体碎片、水柱与进水指示网格及音效提示。
//!
//! 本模块不修改 `spaces/armor_draw*` 与规则包，仅通过公开接口只读观察 `Fleet` 与 `GunFrame`。

mod armor;
mod draw;
mod draw_water;
mod flood_water;
mod guns;

use self::armor::{ArmorSeen, FloodSeen, FloodVisual};
use self::guns::ShellSeen;
use super::{ArmorFxCue, ArmorFxKind};
use crate::game::VoxelGame;
use glam::Vec3;
use mw_gun_deck::GunState;
use mw_space_store::SpaceKey;
use mw_world::Coord;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 活跃海战爆发特效上限，防止百舰齐射无界分配。
pub(super) const MAX_BURSTS: usize = 128;
/// 单帧待派发提示上限。
pub(super) const MAX_CUES: usize = 256;

/// 海战表现事件种类，供渲染粒子、音效与代理事件日志共用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavalFxKind {
    /// 轻炮炮口火光与烟雾。
    MuzzleLight,
    /// 重炮炮口火光与烟雾。
    MuzzleHeavy,
    /// 装甲受击火花与跳弹。
    ArmorSpark,
    /// 装甲重创焦烟。
    ArmorSmoke,
    /// 装甲接缝撕裂爆裂。
    SeamBurst,
    /// 炮弹命中船体（木板/结构碎片与火光）。
    HullHit,
    /// 炮弹命中地形（土石扬尘与碎块）。
    GroundHit,
    /// 炮弹落水掀起水柱与白沫环。
    WaterColumn,
    /// 舱室开始或加速进水的涌水表现。
    FloodRush,
    /// 舱室持续进水时的涌动与船壳呻吟。
    FloodLap,
}

impl NavalFxKind {
    /// 稳定英文标识，用于日志与调试输出。
    pub const fn tag(self) -> &'static str {
        match self {
            Self::MuzzleLight => "muzzle_light",
            Self::MuzzleHeavy => "muzzle_heavy",
            Self::ArmorSpark => "armor_spark",
            Self::ArmorSmoke => "armor_smoke",
            Self::SeamBurst => "seam_burst",
            Self::HullHit => "hull_hit",
            Self::GroundHit => "ground_hit",
            Self::WaterColumn => "water_column",
            Self::FloodRush => "flood_rush",
            Self::FloodLap => "flood_lap",
        }
    }

    /// 对应视觉爆发持续秒数。
    pub(super) const fn duration(self) -> f32 {
        match self {
            Self::MuzzleLight => 1.15,
            Self::MuzzleHeavy => 1.75,
            Self::ArmorSpark => 0.75,
            Self::ArmorSmoke => 1.55,
            Self::SeamBurst => 1.45,
            Self::HullHit => 1.25,
            Self::GroundHit => 1.05,
            Self::WaterColumn => 1.65,
            Self::FloodRush => 1.10,
            Self::FloodLap => 0.90,
        }
    }
}

/// 一条海战视听表现提示。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavalFxCue {
    /// 事件种类。
    pub kind: NavalFxKind,
    /// 世界空间位置（格）。
    pub at: [f64; 3],
    /// 主方向单位向量（炮口朝向、装甲外法线或竖直向上）。
    pub dir: [f32; 3],
    /// 归一强度 `0.0..=1.0`。
    pub intensity: f32,
    /// 相关附着空间编号；无则为 `0`。
    pub space: u32,
    /// 是否由重炮触发。
    pub heavy: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Burst {
    pub(super) kind: NavalFxKind,
    pub(super) at: [f64; 3],
    pub(super) dir: [f32; 3],
    pub(super) intensity: f32,
    pub(super) heavy: bool,
    pub(super) age: f32,
    pub(super) duration: f32,
    pub(super) seed: u64,
}

/// 维护海战特效粒子爆发、待发提示与跨帧差分缓存。
#[derive(Default)]
pub(super) struct NavalFxHost {
    pub(super) bursts: Vec<Burst>,
    cues: VecDeque<NavalFxCue>,
    armor_cues: VecDeque<ArmorFxCue>,
    armor_seen: BTreeMap<SpaceKey, ArmorSeen>,
    flood_seen: BTreeMap<SpaceKey, FloodSeen>,
    flood_visuals: Vec<FloodVisual>,
    prev_turrets: BTreeMap<(u32, [Coord; 3]), GunState>,
    unloading: Option<(u32, [Coord; 3])>,
    seen_shells: BTreeMap<u64, ShellSeen>,
    seen_strikes: BTreeSet<(u64, u64, u8)>,
    primed: bool,
    last_step: u64,
    pub(super) clock: f32,
    seed_seq: u64,
}

pub(super) fn norm_or_up(v: [f32; 3]) -> [f32; 3] {
    Vec3::from_array(v)
        .try_normalize()
        .unwrap_or(Vec3::Y)
        .to_array()
}

impl NavalFxHost {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(super) fn mark_unloading(&mut self, space: u32, ring: [Coord; 3]) {
        self.unloading = Some((space, ring));
    }

    pub(super) fn tick(&mut self, dt: f32) {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.clock = (self.clock + dt) % 10_000.0;
        self.bursts.retain_mut(|b| {
            b.age += dt;
            b.age < b.duration
        });
    }

    pub(super) fn emit(&mut self, cue: NavalFxCue, with_burst: bool) {
        while self.cues.len() >= MAX_CUES {
            self.cues.pop_front();
        }
        self.cues.push_back(cue);
        if with_burst {
            self.push_burst(cue.kind, cue.at, cue.dir, cue.intensity, cue.heavy);
        }
    }

    fn push_burst(
        &mut self,
        kind: NavalFxKind,
        at: [f64; 3],
        dir: [f32; 3],
        intensity: f32,
        heavy: bool,
    ) {
        if self.bursts.len() >= MAX_BURSTS {
            self.bursts.remove(0);
        }
        self.seed_seq = self.seed_seq.wrapping_add(1);
        self.bursts.push(Burst {
            kind,
            at,
            dir: norm_or_up(dir),
            intensity: intensity.clamp(0.1, 1.0),
            heavy,
            age: 0.0,
            duration: kind.duration(),
            seed: self.seed_seq,
        });
    }

    pub(super) fn consume_armor_cue(&mut self, cue: ArmorFxCue) {
        while self.armor_cues.len() >= MAX_CUES {
            self.armor_cues.pop_front();
        }
        self.armor_cues.push_back(cue);
        let kind = match cue.kind {
            ArmorFxKind::Spark => NavalFxKind::ArmorSpark,
            ArmorFxKind::Smoke => NavalFxKind::ArmorSmoke,
            ArmorFxKind::SeamBurst => NavalFxKind::SeamBurst,
        };
        let heavy = matches!(cue.kind, ArmorFxKind::SeamBurst) || cue.intensity >= 0.7;
        self.emit(
            NavalFxCue {
                kind,
                at: cue.at.to_array(),
                dir: norm_or_up(cue.normal.to_array()),
                intensity: cue.intensity.clamp(0.15, 1.0),
                space: cue.space.0,
                heavy,
            },
            true,
        );
    }

    pub(crate) fn take_naval_cues(&mut self) -> Vec<NavalFxCue> {
        self.cues.drain(..).collect()
    }

    pub(super) fn drain_armor_cues(&mut self) -> Vec<ArmorFxCue> {
        self.armor_cues.drain(..).collect()
    }
}

impl super::SpaceHost {
    pub(crate) fn take_naval_cues(&mut self) -> Vec<NavalFxCue> {
        self.naval_fx.take_naval_cues()
    }
}

impl VoxelGame {
    /// 取出待外部消费的装甲受击提示队列（含火花、焦烟与断缝爆裂）。
    pub fn take_armor_fx_cues(&mut self) -> Vec<ArmorFxCue> {
        self.dim.spaces.naval_fx.drain_armor_cues()
    }

    /// 推进海战装甲损伤观察与舱室进水提示。
    pub(crate) fn tick_naval_fx(&mut self, dt: f32) {
        let host = &mut self.dim.spaces;
        host.naval_fx.tick(dt);
        if let Some(yard) = host.yard.as_ref() {
            host.naval_fx
                .observe_vehicles(yard, &host.spaces, &self.registry, dt);
        }
    }
}

#[cfg(test)]
mod tests;
