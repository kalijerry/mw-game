//! 洁净室达标自检报告：汇总洁净度、漏气/门坐标、滤网寿命、供电达标、污染源与修复建议。

use std::collections::BTreeSet;

use mw_world::BlockPos;

use crate::scan::Verdict;
pub use crate::self_check_types::{
    CleanroomParams, CleanroomReport, CleanroomStatus, PollutionKind, PollutionSource,
    RepairAction, RepairHint,
};

/// 滤网寿命低于该百分比时发出更换告警。
pub const LOW_FILTER_WARN_PCT: u8 = 20;

/// 单扇敞开门计入预计扣减的默认百分比。
pub const OPEN_DOOR_PENALTY_PCT: u8 = 5;

/// 相比目标洁净度允许的降级容忍区间（百分点）。
const DEGRADED_MARGIN_PCT: u8 = 20;

fn sorted_unique(coords: &[BlockPos]) -> Vec<BlockPos> {
    let mut set = BTreeSet::new();
    for &p in coords {
        set.insert(p);
    }
    set.into_iter().collect()
}

/// 基于围合检测结论与环境快照生成洁净室达标自检报告。
pub fn inspect_cleanroom(verdict: &Verdict, params: &CleanroomParams) -> CleanroomReport {
    let cleanliness_pct = params.current_cleanliness_pct.min(100);
    let target_cleanliness_pct = params.target_cleanliness_pct.min(100);
    let filter_life_pct = if params.filter_present {
        params.filter_life_pct.min(100)
    } else {
        0
    };
    let power_ok = params.power_supplied && params.power_available_w >= params.power_required_w;

    let open_door_coords = sorted_unique(&params.open_doors);
    let missing_door_coords = sorted_unique(&params.missing_doors);
    let mut pollution_sources = params.pollution_sources.clone();
    pollution_sources.sort_by(|a, b| (a.pos, a.kind).cmp(&(b.pos, b.kind)));

    let mut leak_coords = Vec::new();
    let mut hints = Vec::new();
    let mut shell_ok = false;

    match verdict {
        Verdict::Formed(_) => shell_ok = true,
        Verdict::Leaking(gaps) => {
            leak_coords = sorted_unique(gaps);
            for &pos in &leak_coords {
                hints.push(RepairHint {
                    action: RepairAction::SealLeak,
                    target: Some(pos),
                    summary: "补齐该处缺失或漏气的外壳方块",
                });
            }
        }
        Verdict::TooLarge(_) => hints.push(RepairHint {
            action: RepairAction::PartitionRoom,
            target: None,
            summary: "内部体积超限，建议增设隔断拆分空间",
        }),
        Verdict::Unloaded(pos) => hints.push(RepairHint {
            action: RepairAction::LoadChunks,
            target: Some(*pos),
            summary: "边界触及未加载区块，加载后将自动重检",
        }),
        Verdict::BadSeed => hints.push(RepairHint {
            action: RepairAction::FixSeed,
            target: None,
            summary: "检测起点被外壳占用，请移至室内空气格",
        }),
    }

    for &pos in &missing_door_coords {
        hints.push(RepairHint {
            action: RepairAction::InstallDoor,
            target: Some(pos),
            summary: "该门洞缺少密封门",
        });
    }
    for &pos in &open_door_coords {
        hints.push(RepairHint {
            action: RepairAction::CloseDoor,
            target: Some(pos),
            summary: "请关闭该扇敞开的密封门",
        });
    }
    if !params.filter_present {
        hints.push(RepairHint {
            action: RepairAction::InstallFilter,
            target: None,
            summary: "未安装洁净室滤网",
        });
    } else if filter_life_pct == 0 {
        hints.push(RepairHint {
            action: RepairAction::ReplaceFilter,
            target: None,
            summary: "滤网寿命已耗尽，请立即更换",
        });
    } else if filter_life_pct < LOW_FILTER_WARN_PCT {
        hints.push(RepairHint {
            action: RepairAction::ReplaceFilter,
            target: None,
            summary: "滤网寿命偏低，建议及时更换",
        });
    }
    if !power_ok {
        hints.push(RepairHint {
            action: RepairAction::RestorePower,
            target: None,
            summary: "供电未达标，请检查线路或补充发电功率",
        });
    }
    for src in &pollution_sources {
        hints.push(RepairHint {
            action: RepairAction::RemovePollution,
            target: Some(src.pos),
            summary: src.note,
        });
    }

    let door_penalty = (open_door_coords.len() as u64).saturating_mul(OPEN_DOOR_PENALTY_PCT as u64);
    let source_penalty: u64 = pollution_sources.iter().map(|s| s.penalty_pct as u64).sum();
    let projected_penalty_pct = door_penalty.saturating_add(source_penalty).min(100) as u8;

    let hard_fail = !shell_ok
        || !params.filter_present
        || filter_life_pct == 0
        || !power_ok
        || cleanliness_pct < target_cleanliness_pct.saturating_sub(DEGRADED_MARGIN_PCT);
    let degraded = !missing_door_coords.is_empty()
        || !open_door_coords.is_empty()
        || filter_life_pct < LOW_FILTER_WARN_PCT
        || !pollution_sources.is_empty()
        || cleanliness_pct < target_cleanliness_pct;

    let status = if hard_fail {
        CleanroomStatus::Failed
    } else if degraded {
        CleanroomStatus::Degraded
    } else {
        CleanroomStatus::Ready
    };

    CleanroomReport {
        status,
        cleanliness_pct,
        target_cleanliness_pct,
        projected_penalty_pct,
        leak_coords,
        open_door_coords,
        missing_door_coords,
        filter_present: params.filter_present,
        filter_life_pct,
        power_ok,
        power_available_w: params.power_available_w,
        power_required_w: params.power_required_w,
        pollution_sources,
        hints,
    }
}
