//! 船舱进水、多边沿漫舷与破口灌水、真实进水质量与自由液面重心计算。
//!
//! - 在世界坐标下检查舱室**全部**开口边沿与局地倾斜水线的相对高度，修复单一固定 `lip` 缺陷；
//! - 船体水密壁被破坏后保留原舱室为破损舱（`breached = true`），通过破口按孔口公式真实灌水；
//! - 进水以 [`CargoMassDelta`] 形式叠加真实质量与惯量，并按倾斜水平面计算实时重心与自由液面惯性矩。
use crate::body::Frame;
use crate::cell::{Cell3, DIRS};
use crate::dense::Dense;
use crate::grid::{step, Grid};
use crate::hydro_geom::cell_submerged;
use crate::mass_cache::CargoMassDelta;
use crate::seal::Room;
use crate::skin::center;
use rapier3d::prelude::Vector;
use std::collections::BTreeSet;
mod solve_internal_water_ops;
use solve_internal_water_ops::best_overlap_flood;
use solve_internal_water_ops::collect_openings;
use solve_internal_water_ops::count_wall_faces;
use solve_internal_water_ops::mean_pos;
use solve_internal_water_ops::owners;
use solve_internal_water_ops::solve_internal_water;

/// 孔口流量系数 / 单步最大归一化进水率 / 排水速率 / 液面二分次数 / 晃动阻尼。
const ORIFICE_CD: f32 = 0.62;
const MAX_FLOOD_RATE: f32 = 1.8;
const DRY_DRAIN_INTACT: f32 = 0.0;
const DRY_DRAIN_BREACHED: f32 = 0.35;
const OUT_OF_WATER_BAIL: f32 = 0.45;
const SURFACE_ITERS: usize = 10;
const SLOSH_DAMP: f32 = 0.35;

/// 一个水密舱室、破损进水舱或气囊气室。
#[derive(Clone, Debug)]
pub(crate) struct Hold {
    /// 全部敞开/破损边沿面中心（载具局部坐标）。
    pub openings: Vec<Vector>,
    /// 舱室内部空格坐标（排序后用于重叠匹配与破损追踪）。
    pub raw_cells: Vec<Cell3>,
    /// 舱室内部空格中心点（载具局部坐标）。
    pub cells: Vec<Vector>,
    /// 是否为气囊气室。
    pub gas: bool,
    /// 是否因船壳破损而失去水密性。
    pub breached: bool,
    /// 进水比例（`0.0..=1.0`）。
    pub flood: f32,
    /// 当前姿态下舱内积水的局部质心（格坐标）。
    pub flood_center: Vector,
    /// 当前部分进水时内部自由液面对局部 `(X, Z)` 轴的二次矩 `(I_fs_x, I_fs_z)`。
    pub free_surface_i: (f32, f32),
}

impl Hold {
    /// 舱室容积（格³）。
    pub fn volume(&self) -> f32 {
        self.cells.len() as f32
    }
}

/// 根据新拓扑 `rooms` 与旧舱室列表 `old` 构建最新 `Hold` 列表，同时保留破损进水舱。
pub(crate) fn build_holds(rooms: &[Room], grid: &Grid, dense: &Dense, old: &[Hold]) -> Vec<Hold> {
    let bounds = grid.bounds();
    let mut claimed: BTreeSet<Cell3> = BTreeSet::new();
    let mut out = Vec::with_capacity(rooms.len());

    let owner = owners(old);
    for r in rooms {
        let room_set: BTreeSet<Cell3> = r.cells.iter().copied().collect();
        let openings = collect_openings(&r.cells, &room_set, dense);
        claimed.extend(r.cells.iter().copied());
        let flood = best_overlap_flood(&r.cells, &owner, old);
        let cells: Vec<Vector> = r.cells.iter().map(|&c| center(c)).collect();
        let avg = mean_pos(&cells);
        out.push(Hold {
            openings,
            raw_cells: r.cells.clone(),
            cells,
            gas: r.gas,
            breached: false,
            flood,
            flood_center: avg,
            free_surface_i: (0.0, 0.0),
        });
    }

    // 追踪因船壳破洞而不再被 `rooms_in` 识别为水密的旧舱室，以破损舱身份真实灌水。
    let Some((lo, hi)) = bounds else { return out };
    for o in old.iter().filter(|h| !h.gas && !h.raw_cells.is_empty()) {
        let lost: Vec<Cell3> = o
            .raw_cells
            .iter()
            .copied()
            .filter(|&c| {
                !claimed.contains(&c)
                    && (0..3).all(|i| c[i] >= lo[i] && c[i] <= hi[i])
                    && (!dense.inside(c) || !dense.solid(dense.slot(c)))
            })
            .collect();
        if lost.is_empty() || count_wall_faces(&lost, dense) < 3 {
            continue;
        }
        let lost_set: BTreeSet<Cell3> = lost.iter().copied().collect();
        let openings = collect_openings(&lost, &lost_set, dense);
        let cells: Vec<Vector> = lost.iter().map(|&c| center(c)).collect();
        let avg = mean_pos(&cells);
        claimed.extend(lost.iter().copied());
        out.push(Hold {
            openings,
            raw_cells: lost,
            cells,
            gas: false,
            breached: true,
            flood: o.flood,
            flood_center: avg,
            free_surface_i: (0.0, 0.0),
        });
    }
    out
}

/// 推进各舱室进排水、更新内部倾斜液面质心与自由液面二次矩，并施加晃动阻尼力矩。
///
/// 返回本步全部进水质量增量 [`CargoMassDelta`] 列表及总进水质量。
pub(crate) fn step_holds(
    holds: &mut [Hold],
    f: &mut Frame,
    dt: f32,
    gravity: f32,
    rho_water: f32,
) -> (Vec<CargoMassDelta>, f32) {
    let mut deltas = Vec::new();
    let mut total_flood_mass = 0.0f32;
    let g = gravity.max(0.0);
    let rho_w = rho_water.max(0.0);
    let local_n = f.un_turn(f.water().normal).normalize_or(Vector::Y);

    for h in holds.iter_mut() {
        if h.gas || h.cells.is_empty() {
            h.free_surface_i = (0.0, 0.0);
            continue;
        }
        let vol = h.volume();
        let rate = if !f.near_water() {
            -OUT_OF_WATER_BAIL
        } else if h.openings.is_empty() {
            0.0
        } else {
            let mut sum_q = 0.0f32;
            for &op in &h.openings {
                let head = f.water().depth(f.out(op));
                if head > 0.0 {
                    sum_q += ORIFICE_CD * (2.0 * g * head).sqrt();
                }
            }
            if sum_q > 0.0 {
                (sum_q / vol).min(MAX_FLOOD_RATE)
            } else if h.breached {
                -DRY_DRAIN_BREACHED
            } else {
                -DRY_DRAIN_INTACT
            }
        };
        h.flood = (h.flood + rate * dt).clamp(0.0, 1.0);
        if h.flood <= 1e-6 || rho_w <= 0.0 {
            h.flood = 0.0;
            h.flood_center = mean_pos(&h.cells);
            h.free_surface_i = (0.0, 0.0);
            continue;
        }
        let v_flood = h.flood * vol;
        let (com_local, fs_i) = solve_internal_water(&h.cells, v_flood, local_n, h.flood < 0.999);
        (h.flood_center, h.free_surface_i) = (com_local, fs_i);
        let m_flood = rho_w * v_flood;
        total_flood_mass += m_flood;
        deltas.push(CargoMassDelta {
            cell: [0, 0, 0],
            mass: m_flood,
            local_offset: (com_local - Vector::splat(0.5)).into(),
        });
        // 自由液面晃动阻尼：仅抑制部分进水时的横/纵摇角速度，不引入假扶正力矩。
        if h.flood > 0.01 && h.flood < 0.999 {
            let ls = f.un_turn(f.spin);
            let max_tau = (f.nimble().max(1e-6) * dt).recip() * 0.25;
            let tau = Vector::new(
                -ls.x * (m_flood + fs_i.1 * 0.05) * SLOSH_DAMP,
                0.0,
                -ls.z * (m_flood + fs_i.0 * 0.05) * SLOSH_DAMP,
            )
            .clamp_length_max(max_tau);
            f.torque += f.turn(tau);
        }
    }
    (deltas, total_flood_mass)
}
