//! 魔法失稳停机、里程碑、稳态运转与主线通关判定的世界级系统与只读门面。
//!
//! 规则实现全部复用 `mw-mod-magic`（#4374）；本模块只负责在站点运行时世界里
//! 汇总研究、生质核心、祭坛仪式、失稳计数与里程碑进度，保证单机与独立服务端
//! 在相同输入与游戏时间下得到逐位一致的快照和一次性通关结算事件。

use mw_mod_magic::{AltarView, CoreView, TeamResearch, ALTAR_ID, CORE_ID, RESEARCH_ID};
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, BuildError, Builder, Context, Coord, Module, Stage, System, Wake};
use std::collections::BTreeMap;

mod cmd;
mod codec;
mod query;

pub use query::{magic_victory_snapshot, magic_warp_view};

pub use mw_mod_magic::{
    core_research_progress, evaluate_magic_victory, verify_base_spectra_no_arbitrage, BurnerView,
    EssenceBurner, MagicVictoryInput, MagicVictoryReport, MagicVictorySettled,
    MagicVictorySnapshot, MagicVictoryState, MilestoneTracker, StableRunTracker, WarpGuard,
    WarpView, ALL_MILESTONE_EVENTS, BURNER_ID, MAGIC_VICTORY_ID, SURVEY_ZONE_COUNT,
    VICTORY_CORE_RESEARCHES, WARP_STOP_AT, WARP_WARN_AT,
};

/// 魔法进度与失稳状态的世界级模块（不绑定方块）。
pub struct MagicProgressModule;

impl Module for MagicProgressModule {
    fn id(&self) -> &'static str {
        MAGIC_VICTORY_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(MagicProgress::default())
    }
}

/// 魔法进度系统的只读快照，供站点页、单机宿主与独立服务端共享。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MagicProgressSnapshot {
    /// 各注谐台坐标当前的失稳状态（仅保留计数大于 0 的记录）。
    pub warps: BTreeMap<BlockPos, WarpView>,
    /// 已达成里程碑的位域（与 [`ALL_MILESTONE_EVENTS`] 对应）。
    pub milestones_mask: u8,
    /// 已达成的主线里程碑数量。
    pub milestones_done: usize,
    /// 当前连续无失稳运转的游戏毫秒数。
    pub stable_run_ms: u64,
    /// 稳态运转目标时长（游戏毫秒）。
    pub stable_target_ms: u64,
    /// 是否已达成稳态运转里程碑。
    pub stable_reached: bool,
    /// 已记录的有效谐场勘测区数。
    pub surveyed_zones: usize,
    /// 是否已完成共振晶注谐。
    pub crystal_infused: bool,
    /// 显式记录的高阶仪式完成次数。
    pub recorded_high_rituals: u32,
    /// 通关评估与锁存状态快照。
    pub victory: MagicVictorySnapshot,
    /// 是否已向外发出过一次通关广播。
    pub victory_announced: bool,
}

impl MagicProgressSnapshot {
    /// 查询 `pos` 处注谐台的失稳视图；无失稳记录时返回零失稳默认视图。
    pub fn warp_at(&self, pos: [Coord; 3]) -> WarpView {
        self.warps
            .get(&BlockPos::new(pos[0], pos[1], pos[2]))
            .copied()
            .unwrap_or_else(|| WarpGuard::new().view())
    }

    /// 所有注谐台中的最大失稳计数。
    pub fn max_warp_counter(&self) -> u32 {
        self.warps.values().map(|w| w.counter).max().unwrap_or(0)
    }

    /// 是否存在任意被失稳停机的注谐台。
    pub fn any_halted(&self) -> bool {
        self.warps.values().any(|w| !w.can_start)
    }

    /// 若已首次通关且尚未被宿主确认广播，则返回结算事件。
    pub fn pending_victory(&self) -> Option<MagicVictorySettled> {
        if !self.victory.settled || self.victory_announced {
            return None;
        }
        Some(MagicVictorySettled {
            settled_at_ms: self.victory.settled_at_ms?,
            completed_count: self.victory.completed_count,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct MagicProgress {
    warps: BTreeMap<BlockPos, WarpGuard>,
    milestones_mask: u8,
    milestones: MilestoneTracker,
    stable_run: StableRunTracker,
    settled_ms: u64,
    surveyed_zones: u8,
    crystal_infused: bool,
    recorded_high_rituals: u32,
    victory: MagicVictoryState,
    last_report: MagicVictoryReport,
    announced: bool,
    sync_pending: bool,
}

use query::build_report;

impl MagicProgress {
    fn total_warp(&self) -> u32 {
        self.warps
            .values()
            .fold(0u32, |acc, g| acc.saturating_add(g.counter()))
    }

    fn local_report(&self) -> MagicVictoryReport {
        build_report(
            self.milestones.count(),
            self.stable_run.reached(),
            usize::from(self.surveyed_zones),
            self.crystal_infused,
            self.recorded_high_rituals,
            None,
            None,
            None,
        )
    }

    fn next_wake(&self, now_ms: u64) -> Wake {
        if !self.stable_run.reached() && self.total_warp() == 0 {
            let rem = self
                .stable_run
                .target_ms()
                .saturating_sub(self.stable_run.run_ms());
            if rem > 0 {
                return now_ms.checked_add(rem).map_or(Wake::Idle, Wake::At);
            }
        }
        Wake::Idle
    }

    fn settle_stable(&mut self, now_ms: u64) {
        let dt = now_ms.saturating_sub(self.settled_ms);
        if dt > 0 {
            self.stable_run.step(dt, self.total_warp());
            self.settled_ms = now_ms;
        }
    }
}

impl System for MagicProgress {
    type Snapshot = MagicProgressSnapshot;

    fn name(&self) -> &'static str {
        MAGIC_VICTORY_ID
    }

    fn stage(&self) -> Stage {
        Stage::PostSim
    }

    fn reads(&self) -> &[&'static str] {
        &[RESEARCH_ID, CORE_ID, ALTAR_ID]
    }

    fn first_wake(&self) -> Wake {
        self.next_wake(0)
    }

    fn wake_after_command(&self, now_ms: u64) -> Option<Wake> {
        if self.sync_pending {
            Some(now_ms.checked_add(1).map_or(Wake::Idle, Wake::At))
        } else {
            Some(self.next_wake(now_ms))
        }
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        let before = self.snapshot();
        self.settle_stable(now);
        self.sync_pending = false;
        let team = ctx.read::<TeamResearch>(RESEARCH_ID).map(|(_, s)| s);
        let cores = ctx.read::<SiteViews<CoreView>>(CORE_ID).map(|(_, s)| s);
        let altars = ctx.read::<SiteViews<AltarView>>(ALTAR_ID).map(|(_, s)| s);
        let report = build_report(
            self.milestones.count(),
            self.stable_run.reached(),
            usize::from(self.surveyed_zones),
            self.crystal_infused,
            self.recorded_high_rituals,
            team,
            cores,
            altars,
        );
        self.last_report = report;
        let _ = self.victory.observe(&report, now);
        if self.snapshot() != before {
            ctx.changed();
        }
        self.next_wake(now)
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(payload).map_err(|_| "魔法进度命令须为 UTF-8")?;
        self.run_command(now_ms, text)
    }

    fn snapshot(&self) -> Self::Snapshot {
        MagicProgressSnapshot {
            warps: self.warps.iter().map(|(&p, g)| (p, g.view())).collect(),
            milestones_mask: self.milestones_mask,
            milestones_done: self.milestones.count(),
            stable_run_ms: self.stable_run.run_ms(),
            stable_target_ms: self.stable_run.target_ms(),
            stable_reached: self.stable_run.reached(),
            surveyed_zones: usize::from(self.surveyed_zones),
            crystal_infused: self.crystal_infused,
            recorded_high_rituals: self.recorded_high_rituals,
            victory: self.victory.snapshot(self.last_report),
            victory_announced: self.announced,
        }
    }

    fn save(&self) -> Vec<u8> {
        codec::encode(self)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("未知魔法进度版本".into());
        }
        codec::decode(bytes)
    }
}
