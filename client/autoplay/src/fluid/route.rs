//! 通用流体线版面：支持任意位置的化工反应炉、单/双支线和混合单格/多格机器。
//!
//! 每台机器及反应炉统一朝北、电力接在南面，整条线按递归子树矩形排布，
//! 保证不同流体管网互不相邻、端点仅接触目标接口、反向段自动标出流向箭头。

mod build;
mod model;
#[cfg(test)]
mod tests;

use super::chain::Plan;
use super::reactor::is_reactor;
use build::place_line;
use model::{plan_spec, Placed};

/// 箭头与贴面件的面序号，与 `mw-factory-host` 箭头编码一致。
pub(super) const EAST: u8 = 0;
pub(super) const WEST: u8 = 1;
pub(super) const UP: u8 = 2;
pub(super) const DOWN: u8 = 3;
pub(super) const SOUTH: u8 = 4;
pub(super) const NORTH: u8 = 5;

/// 摆某节管之前，需在指定机器面贴上的泵件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CoverOp {
    pub(super) cell: [i32; 3],
    pub(super) machine: [i32; 3],
    pub(super) face: u8,
    pub(super) pull: bool,
    pub(super) outlet: u8,
}

/// 一段独立流体管的完整路径与端点，供构建箭头和单元测试核对拓扑不变量。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PipeRun {
    pub(super) source: [i32; 3],
    pub(super) target: [i32; 3],
    pub(super) cells: Vec<[i32; 3]>,
    pub(super) source_outlet: u8,
    pub(super) target_inlet: u8,
    pub(super) source_is_reactor: bool,
    pub(super) target_is_reactor: bool,
}

/// 通用版面计算结果。
pub(super) struct Routed {
    pub(super) pieces: Vec<(String, [i32; 3])>,
    pub(super) homes: Vec<[i32; 3]>,
    pub(super) bulk: Vec<[i32; 3]>,
    pub(super) covers: Vec<CoverOp>,
    pub(super) arrows: Vec<([i32; 3], u8)>,
    pub(super) vents: Vec<([i32; 3], u8)>,
    pub(super) sources: Vec<([i32; 3], [i32; 3])>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) runs: Vec<PipeRun>,
}

/// 判断整条线（含各级支线）是否包含至少一台化工反应炉。
pub(super) fn has_reactor(plan: &Plan) -> bool {
    plan.main
        .iter()
        .chain(plan.side_stages())
        .any(|s| is_reactor(&s.machine))
}

/// 从 `from` 指向邻格 `to` 的面序号。
pub(super) fn arrow_for(from: [i32; 3], to: [i32; 3]) -> Option<u8> {
    match [to[0] - from[0], to[1] - from[1], to[2] - from[2]] {
        [1, 0, 0] => Some(EAST),
        [-1, 0, 0] => Some(WEST),
        [0, 1, 0] => Some(UP),
        [0, -1, 0] => Some(DOWN),
        [0, 0, 1] => Some(SOUTH),
        [0, 0, -1] => Some(NORTH),
        _ => None,
    }
}

/// 按递归树版面排出全部机器、电列、流体管、贴泵与箭头，整体平移到非负水平象限。
pub(super) fn layout_plan(
    plan: &Plan,
    footprint: &dyn Fn(&str) -> Vec<[i32; 3]>,
    cable_of: &dyn Fn(&str) -> &'static str,
) -> Routed {
    let spec = plan_spec(plan);
    let mut placed = place_line(&spec, footprint, cable_of);
    let dx = -placed.x_min;
    let dz = -placed.z_min;
    placed.shift_by(dx, dz);
    finalize(placed)
}

fn finalize(placed: Placed) -> Routed {
    let mut pieces = placed.machines;
    pieces.extend(placed.power);
    let mut covers = Vec::new();
    let mut arrows = Vec::new();
    let mut deferred = Vec::new();
    for run in &placed.runs {
        let first = run.cells[0];
        let last = *run.cells.last().expect("非空管路");
        let mut hold = [None, None];
        if !run.source_is_reactor && run.source_outlet > 1 {
            let face = arrow_for(run.source, first).expect("首节管贴源端");
            covers.push(CoverOp {
                cell: first,
                machine: run.source,
                face,
                pull: false,
                outlet: run.source_outlet,
            });
            hold[0] = Some(first);
        }
        if !run.target_is_reactor && run.target_inlet > 1 {
            let face = arrow_for(run.target, last).expect("末节管贴目标端");
            covers.push(CoverOp {
                cell: last,
                machine: run.target,
                face,
                pull: true,
                outlet: run.target_inlet,
            });
            hold[1] = Some(last);
        }
        if (run.source[0], run.source[1], run.source[2])
            > (run.target[0], run.target[1], run.target[2])
        {
            let next = run.cells.get(1).copied().unwrap_or(run.target);
            arrows.push((first, arrow_for(first, next).expect("箭头指向邻格")));
        }
        for &cell in &run.cells {
            if hold.contains(&Some(cell)) {
                deferred.push(("fluid_pipe".to_owned(), cell));
            } else {
                pieces.push(("fluid_pipe".to_owned(), cell));
            }
        }
    }
    pieces.extend(deferred);
    pieces.extend(placed.flares);
    Routed {
        pieces,
        homes: placed.homes,
        bulk: placed.bulk,
        covers,
        arrows,
        vents: placed.vents,
        sources: placed.sources,
        runs: placed.runs,
    }
}
