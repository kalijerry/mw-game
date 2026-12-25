//! `magic_progress` 的通关报告聚合与只读查询门面。

use super::{
    evaluate_magic_victory, MagicProgressSnapshot, MagicVictoryInput, MagicVictoryReport,
    MagicVictorySnapshot, WarpView,
};
use mw_mod_magic::{AltarView, CoreView, TeamResearch};
use mw_runtime::sites::SiteViews;
use mw_runtime::{Coord, World};

#[allow(clippy::too_many_arguments)]
pub(super) fn build_report(
    milestones_done: usize,
    stable_run_done: bool,
    surveyed_zones: usize,
    crystal_infused: bool,
    recorded_high_rituals: u32,
    team: Option<&TeamResearch>,
    cores: Option<&SiteViews<CoreView>>,
    altars: Option<&SiteViews<AltarView>>,
) -> MagicVictoryReport {
    let mut input = MagicVictoryInput {
        surveyed_zones,
        crystal_infused,
        stable_run_done,
        milestones_done,
        ..MagicVictoryInput::default()
    };
    if let Some(t) = team {
        input = input.with_research(t);
    }
    if let Some(cs) = cores {
        for core in cs.values() {
            input = input.with_core(core);
        }
    }
    let altar_runs = altars.map_or(0, |a| {
        a.values()
            .map(|v| v.launched)
            .fold(0u32, u32::saturating_add)
    });
    input.high_rituals_done = recorded_high_rituals.max(altar_runs);
    evaluate_magic_victory(&input)
}

/// 读取 `pos` 处注谐台的失稳状态；未装配魔法进度系统时为 `None`。
pub fn magic_warp_view(sim: &World, pos: [Coord; 3]) -> Option<WarpView> {
    let (_, snap) = sim.snapshot::<MagicProgressSnapshot>()?;
    Some(snap.warp_at(pos))
}

/// 读取魔法主线通关快照，并结合当前研究、核心与祭坛视图刷新即时报告。
pub fn magic_victory_snapshot(sim: &World) -> Option<MagicVictorySnapshot> {
    let (_, snap) = sim.snapshot::<MagicProgressSnapshot>()?;
    let team = sim.snapshot::<TeamResearch>().map(|(_, s)| s);
    let cores = sim.snapshot::<SiteViews<CoreView>>().map(|(_, s)| s);
    let altars = sim.snapshot::<SiteViews<AltarView>>().map(|(_, s)| s);
    let report = build_report(
        snap.milestones_done,
        snap.stable_reached,
        snap.surveyed_zones,
        snap.crystal_infused,
        snap.recorded_high_rituals,
        team,
        cores,
        altars,
    );
    Some(MagicVictorySnapshot {
        report,
        ..snap.victory
    })
}
