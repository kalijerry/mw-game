//! 只读载具蓝图清单、车队总览快照与姿态角换算。
//!
//! 隔离底层 `mw-vehicle-plan` 与 `mw-fleet` 类型：对外仅导出纯标量/字符串视图，供 `mw-ui` 与桌面端使用。
use super::dash::{classify_craft, finite_or_zero, Craft};
use crate::game::VoxelGame;
use mw_motion::Pose;
use mw_vehicle_plan::PlanCategory;

/// 载具姿态与升降速只读快照（用于驾驶舱人工地平线、航向弧与爬升率箭头）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DashAttitude {
    /// 俯仰角（度；抬头为正，低头为负）。
    pub pitch_deg: f32,
    /// 横滚角（度；右倾为正，左倾为负）。
    pub roll_deg: f32,
    /// 航向角（度；0 = 北/-Z，90 = 东/+X，范围 `0.0..360.0`）。
    pub heading_deg: f32,
    /// 垂直爬升/下降速率（格/秒；上升为正）。
    pub climb_rate: f32,
}

/// 从载具姿态 [`Pose`] 提取欧拉姿态角与垂直速率（非有限值安全归零）。
#[must_use]
pub fn attitude_from_pose(pose: &Pose) -> DashAttitude {
    let fwd = pose.way_out([0.0, 0.0, -1.0]);
    let right = pose.way_out([1.0, 0.0, 0.0]);
    let up = pose.way_out([0.0, 1.0, 0.0]);
    let pitch_deg = if fwd[1].is_finite() {
        fwd[1].clamp(-1.0, 1.0).asin().to_degrees() as f32
    } else {
        0.0
    };
    let roll_deg = if right[1].is_finite() && up[1].is_finite() {
        (-right[1]).atan2(up[1]).to_degrees() as f32
    } else {
        0.0
    };
    let heading_deg = if fwd[0].is_finite() && fwd[2].is_finite() {
        fwd[0].atan2(-fwd[2]).to_degrees().rem_euclid(360.0) as f32
    } else {
        0.0
    };
    let climb_rate = finite_or_zero(pose.velocity[1] as f32);
    DashAttitude {
        pitch_deg: finite_or_zero(pitch_deg),
        roll_deg: finite_or_zero(roll_deg),
        heading_deg: finite_or_zero(heading_deg),
        climb_rate,
    }
}

/// 蓝图与车队的载具介质分类（陆/水/空）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlueprintKind {
    Land,
    Water,
    Air,
}

/// 蓝图所需单种部件条目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlueprintPartView {
    /// 完整方块键（如 `base:planks`）。
    pub key: String,
    /// 所需数量。
    pub count: u32,
}

/// 单份官方预设载具蓝图只读快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlueprintView {
    /// 蓝图编号（如 `car`、`plane`）。
    pub id: &'static str,
    /// 陆/水/空分类。
    pub kind: BlueprintKind,
    /// 包围盒尺寸 `[宽 X, 高 Y, 长 Z]`（格）。
    pub size: [i32; 3],
    /// 总方块数。
    pub total_blocks: u32,
    /// 部件数量清单（按数量降序、键名升序）。
    pub parts: Vec<BlueprintPartView>,
}

/// 返回全部官方预设载具蓝图的只读材料与尺寸摘要。
#[must_use]
pub fn vehicle_blueprints() -> Vec<BlueprintView> {
    mw_vehicle_plan::PLANS
        .iter()
        .filter_map(|&id| {
            let plan = mw_vehicle_plan::plan(id)?;
            let mut lo = [i32::MAX; 3];
            let mut hi = [i32::MIN; 3];
            let mut total_blocks = 0u32;
            for (c, _) in plan.cells() {
                total_blocks += 1;
                for i in 0..3 {
                    lo[i] = lo[i].min(c[i]);
                    hi[i] = hi[i].max(c[i]);
                }
            }
            let size = if total_blocks == 0 {
                [0; 3]
            } else {
                std::array::from_fn(|i| hi[i] - lo[i] + 1)
            };
            let mut parts: Vec<BlueprintPartView> = plan
                .parts()
                .into_iter()
                .map(|(k, count)| BlueprintPartView {
                    key: k.to_owned(),
                    count,
                })
                .collect();
            parts.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.key.cmp(&b.key)));
            let kind = match mw_vehicle_plan::plan_category(id)? {
                PlanCategory::Land => BlueprintKind::Land,
                PlanCategory::Water => BlueprintKind::Water,
                PlanCategory::Air => BlueprintKind::Air,
            };
            Some(BlueprintView {
                id,
                kind,
                size,
                total_blocks,
                parts,
            })
        })
        .collect()
}

/// 世界中一辆已激活/登记载具的只读摘要。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FleetEntryView {
    /// 空间编号。
    pub id: u32,
    /// 载具类别。
    pub craft: Craft,
    /// 当前位置（格）。
    pub pos: [f64; 3],
    /// 是否休眠中。
    pub asleep: bool,
    /// 是否正被当前玩家驾驶。
    pub driving: bool,
    /// 是否已停靠对接。
    pub docked: bool,
    /// 电动机是否欠电。
    pub low_power: bool,
    /// 舱室进水比例（`0.0..=1.0`）。
    pub flood_pct: f32,
}

impl VoxelGame {
    /// 读取当前维度中已登记载具的轻量只读总览（供车队管理面板使用）。
    #[must_use]
    pub fn fleet_overview(&self) -> Vec<FleetEntryView> {
        let Some(yard) = self.dim.spaces.yard.as_ref() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for key in yard.fleet.keys() {
            let Some(pose) = yard.fleet.shown(key) else {
                continue;
            };
            let Some(space) = self.dim.spaces.spaces.get(key) else {
                continue;
            };
            let craft = classify_craft(&space.cells(), &yard.catalog);
            let status = yard.fleet.status(key);
            let driving = yard.driving == Some(key);
            let gauge = if driving {
                yard.fleet.gauge(key, &yard.meter.docked)
            } else {
                mw_fleet::Gauge::default()
            };
            let docked =
                gauge.loads || gauge.unloads || gauge.fills || gauge.drains || gauge.plugged;
            let low_power = gauge.power.is_some_and(|p| p < 100);
            let flood_pct = status
                .map(|s| finite_or_zero(s.telemetry.flood_pct).clamp(0.0, 1.0))
                .unwrap_or(0.0);
            out.push(FleetEntryView {
                id: key.0,
                craft,
                pos: pose.at,
                asleep: status.is_some_and(|s| s.asleep),
                driving,
                docked,
                low_power,
                flood_pct,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_motion::Quat;

    #[test]
    fn blueprints_expose_all_presets_with_sizes_and_parts() {
        let list = vehicle_blueprints();
        let ids: Vec<&str> = list.iter().map(|b| b.id).collect();
        let want = [
            "car",
            "truck",
            "digger",
            "boat",
            "submarine",
            "balloon",
            "airship",
            "plane",
        ];
        assert_eq!(ids, want);
        for bp in &list {
            assert!(bp.total_blocks > 0, "{}", bp.id);
            assert!(bp.size.iter().all(|&s| s > 0), "{}", bp.id);
            assert!(!bp.parts.is_empty(), "{}", bp.id);
            let sum: u32 = bp.parts.iter().map(|p| p.count).sum();
            assert_eq!(sum, bp.total_blocks, "{}", bp.id);
        }
        use BlueprintKind::{Air, Land, Water};
        let kinds: Vec<BlueprintKind> = list.iter().map(|b| b.kind).collect();
        assert_eq!(kinds, [Land, Land, Land, Water, Water, Air, Air, Air]);
    }

    #[test]
    fn attitude_from_pose_handles_level_pitch_heading_and_nan() {
        let level = Pose {
            at: [0.0; 3],
            turn: Quat::IDENTITY,
            velocity: [0.0, 3.5, -10.0],
            spin: [0.0; 3],
        };
        let a = attitude_from_pose(&level);
        assert!(a.pitch_deg.abs() < 1e-3);
        assert!(a.roll_deg.abs() < 1e-3);
        assert!(a.heading_deg.abs() < 1e-3);
        assert!((a.climb_rate - 3.5).abs() < 1e-4);

        let nose_up = Pose {
            at: [0.0; 3],
            turn: Quat([
                (15.0_f64.to_radians() / 2.0).sin(),
                0.0,
                0.0,
                (15.0_f64.to_radians() / 2.0).cos(),
            ]),
            velocity: [0.0; 3],
            spin: [0.0; 3],
        };
        assert!((attitude_from_pose(&nose_up).pitch_deg - 15.0).abs() < 0.1);

        let bad = Pose {
            at: [0.0; 3],
            turn: Quat([f64::NAN, 0.0, 0.0, 1.0]),
            velocity: [0.0, f64::INFINITY, 0.0],
            spin: [0.0; 3],
        };
        let b = attitude_from_pose(&bad);
        assert_eq!(b.pitch_deg, 0.0);
        assert_eq!(b.roll_deg, 0.0);
        assert_eq!(b.heading_deg, 0.0);
        assert_eq!(b.climb_rate, 0.0);
    }
}
