//! 统一首领/袭击事件进度条快照账本与信标/潮涌光环增益叠加汇总（纯整数、确定性）。
//! 无墙钟、无线程、无文件 I/O、无 `unsafe`；世界坐标统一使用 64 位 [`Coord`]。

use std::collections::BTreeMap;

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

use crate::beacon_conduit::{conduit_affects_pos, BeaconPower, BeaconState, ConduitStatus};
use crate::deep_warden::DeepWardenState;
use crate::village_raid::{RaidPhase, VillageRaidState};
use crate::wither_boss::{WitherBossState, WitherPhase};

pub const PROGRESS_BPS_SCALE: u16 = 10_000;
pub const TITLE_KEY_WITHER_BOSS: &str = "boss.wither_decay";
pub const TITLE_KEY_DEEP_WARDEN: &str = "boss.deep_warden";
pub const TITLE_KEY_VILLAGE_RAID: &str = "event.village_raid";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BossBarColor {
    Purple,
    Blue,
    Red,
    White,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BossBarStyle {
    Solid,
    Segments6,
    Segments10,
    Segments12,
    Segments20,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BossEventKind {
    WitherBoss,
    DeepWarden,
    VillageRaid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BossBarId {
    pub kind: BossEventKind,
    pub source_id: u64,
}

impl BossBarId {
    pub const fn new(kind: BossEventKind, source_id: u64) -> Self {
        Self { kind, source_id }
    }
    pub fn stable_key(&self) -> String {
        let p = match self.kind {
            BossEventKind::WitherBoss => "wither",
            BossEventKind::DeepWarden => "deep_warden",
            BossEventKind::VillageRaid => "village_raid",
        };
        format!("{p}:{}", self.source_id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BossBarView {
    pub id: BossBarId,
    pub title_key: String,
    pub color: BossBarColor,
    pub style: BossBarStyle,
    pub progress_bps: u16,
    pub active: bool,
}

pub fn ratio_bps(current: u32, max: u32) -> u16 {
    if max == 0 {
        return 0;
    }
    ((u64::from(current) * u64::from(PROGRESS_BPS_SCALE)) / u64::from(max))
        .min(u64::from(PROGRESS_BPS_SCALE)) as u16
}

fn bar(kind: BossEventKind, id: u64, color: BossBarColor, bps: u16, active: bool) -> BossBarView {
    let (title_key, style) = match kind {
        BossEventKind::WitherBoss => (TITLE_KEY_WITHER_BOSS, BossBarStyle::Solid),
        BossEventKind::DeepWarden => (TITLE_KEY_DEEP_WARDEN, BossBarStyle::Solid),
        BossEventKind::VillageRaid => (TITLE_KEY_VILLAGE_RAID, BossBarStyle::Segments10),
    };
    BossBarView {
        id: BossBarId::new(kind, id),
        title_key: title_key.to_owned(),
        color,
        style,
        progress_bps: if active { bps } else { 0 },
        active,
    }
}

pub fn project_wither_bar(source_id: u64, s: &WitherBossState) -> BossBarView {
    let color = if matches!(s.phase, WitherPhase::ArmoredCharge) {
        BossBarColor::Red
    } else {
        BossBarColor::Purple
    };
    let bps = ratio_bps(s.health, s.max_health);
    bar(
        BossEventKind::WitherBoss,
        source_id,
        color,
        bps,
        !s.is_defeated(),
    )
}

pub fn project_deep_warden_bar(source_id: u64, s: &DeepWardenState) -> BossBarView {
    let bps = ratio_bps(s.health, s.max_health);
    bar(
        BossEventKind::DeepWarden,
        source_id,
        BossBarColor::Blue,
        bps,
        s.is_active(),
    )
}

pub fn project_village_raid_bar(source_id: u64, s: &VillageRaidState) -> BossBarView {
    let bps = match s.phase {
        RaidPhase::Preparing { .. } => PROGRESS_BPS_SCALE,
        RaidPhase::Active {
            wave_total_enemies,
            enemies_remaining,
        } => ratio_bps(enemies_remaining, wave_total_enemies),
        RaidPhase::Victory | RaidPhase::Defeat | RaidPhase::Expired => 0,
    };
    bar(
        BossEventKind::VillageRaid,
        source_id,
        BossBarColor::Red,
        bps,
        !s.is_finished(),
    )
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BossEventLedger {
    bars: BTreeMap<BossBarId, BossBarView>,
}

impl BossEventLedger {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn apply_view(&mut self, view: BossBarView) -> Option<BossBarView> {
        let id = view.id;
        if view.active {
            self.bars.insert(id, view.clone());
            Some(view)
        } else {
            self.bars.remove(&id);
            None
        }
    }
    pub fn sync_wither(&mut self, id: u64, s: &WitherBossState) -> Option<BossBarView> {
        self.apply_view(project_wither_bar(id, s))
    }
    pub fn sync_deep_warden(&mut self, id: u64, s: &DeepWardenState) -> Option<BossBarView> {
        self.apply_view(project_deep_warden_bar(id, s))
    }
    pub fn sync_village_raid(&mut self, id: u64, s: &VillageRaidState) -> Option<BossBarView> {
        self.apply_view(project_village_raid_bar(id, s))
    }
    pub fn remove(&mut self, id: BossBarId) -> Option<BossBarView> {
        self.bars.remove(&id)
    }
    pub fn prune_inactive(&mut self) -> usize {
        let before = self.bars.len();
        self.bars.retain(|_, b| b.active);
        before - self.bars.len()
    }
    pub fn clear(&mut self) {
        self.bars.clear();
    }
    pub fn active_count(&self) -> usize {
        self.bars.values().filter(|b| b.active).count()
    }
    pub fn get(&self, id: BossBarId) -> Option<&BossBarView> {
        self.bars.get(&id)
    }
    pub fn snapshot(&self) -> Vec<BossBarView> {
        self.bars.values().filter(|b| b.active).cloned().collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AuraEffectKind {
    Speed,
    Haste,
    Resistance,
    JumpBoost,
    Strength,
    Regeneration,
    WaterBreathing,
    NightVision,
}

impl From<BeaconPower> for AuraEffectKind {
    fn from(v: BeaconPower) -> Self {
        match v {
            BeaconPower::Speed => Self::Speed,
            BeaconPower::Haste => Self::Haste,
            BeaconPower::Resistance => Self::Resistance,
            BeaconPower::JumpBoost => Self::JumpBoost,
            BeaconPower::Strength => Self::Strength,
            BeaconPower::Regeneration => Self::Regeneration,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuraEffectSummary {
    pub effect: AuraEffectKind,
    pub level: u8,
    pub duration_ticks: u32,
    pub source_count: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConduitAuraSource {
    pub pos: [Coord; 3],
    pub status: ConduitStatus,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuraStackSummary {
    pub effects: Vec<AuraEffectSummary>,
    pub active_beacon_sources: u16,
    pub active_conduit_sources: u16,
}

fn merge_effect(
    merged: &mut BTreeMap<AuraEffectKind, AuraEffectSummary>,
    effect: AuraEffectKind,
    level: u8,
    duration_ticks: u32,
) {
    let e = merged.entry(effect).or_insert(AuraEffectSummary {
        effect,
        level: 0,
        duration_ticks: 0,
        source_count: 0,
    });
    e.level = e.level.max(level);
    e.duration_ticks = e.duration_ticks.max(duration_ticks);
    e.source_count = e.source_count.saturating_add(1);
}

pub fn summarize_aura_buffs(
    target_pos: [Coord; 3],
    beacons: &[BeaconState],
    conduits: &[ConduitAuraSource],
) -> AuraStackSummary {
    let mut merged = BTreeMap::new();
    let (mut active_beacon_sources, mut active_conduit_sources) = (0u16, 0u16);
    for b in beacons.iter().filter(|b| b.affects_pos(target_pos)) {
        let (p, s) = b.active_buffs();
        if p.is_some() || s.is_some() {
            active_beacon_sources = active_beacon_sources.saturating_add(1);
        }
        for buff in [p, s].into_iter().flatten() {
            let eff = buff.power.into();
            merge_effect(&mut merged, eff, buff.level, buff.duration_ticks);
        }
    }
    for c in conduits
        .iter()
        .filter(|c| conduit_affects_pos(&c.status, c.pos, target_pos))
    {
        active_conduit_sources = active_conduit_sources.saturating_add(1);
        let flags = [
            (
                c.status.grants_water_breathing,
                AuraEffectKind::WaterBreathing,
            ),
            (c.status.grants_night_vision, AuraEffectKind::NightVision),
            (c.status.grants_haste, AuraEffectKind::Haste),
        ];
        for (on, eff) in flags {
            if on {
                merge_effect(&mut merged, eff, 1, 0);
            }
        }
    }
    AuraStackSummary {
        effects: merged.into_values().collect(),
        active_beacon_sources,
        active_conduit_sources,
    }
}
