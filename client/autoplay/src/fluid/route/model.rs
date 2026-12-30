//! 通用流体版面的子树模型、机器接管尺寸与平移合并辅助。

use super::PipeRun;
use crate::fluid::chain::{Plan, Side, Stage};
use crate::fluid::nested::edge;
use crate::fluid::reactor::{is_reactor, FLUID_IN, FLUID_OUT};
use crate::fluid::SHORE_PUMP;

pub(super) struct LineSpec<'a> {
    pub(super) stages: &'a [Stage],
    pub(super) outlet: u8,
    pub(super) branches: Vec<(usize, LineSpec<'a>)>,
}

fn side_spec(side: &Side) -> LineSpec<'_> {
    let mut branches = Vec::new();
    if let Some(child) = &side.nested {
        branches.push((child.join, side_spec(child)));
    }
    LineSpec {
        stages: &side.stages,
        outlet: side.outlet,
        branches,
    }
}

pub(super) fn plan_spec(plan: &Plan) -> LineSpec<'_> {
    let branches = plan.sides.iter().map(|s| (s.join, side_spec(s))).collect();
    LineSpec {
        stages: &plan.main,
        outlet: 1,
        branches,
    }
}

/// 一台机器在自身主格为原点时的接管与占格特征。
pub(super) struct Metrics {
    pub(super) reactor: bool,
    pub(super) shape: Vec<[i32; 3]>,
    pub(super) x_lo: i32,
    pub(super) x_hi: i32,
    pub(super) z_lo: i32,
    pub(super) z_hi: i32,
    pub(super) in0_edge: i32,
    pub(super) in1_edge: i32,
    pub(super) out_edge: i32,
    pub(super) power_z: Option<i32>,
    pub(super) flare_y: i32,
}

impl Metrics {
    pub(super) fn of(stage: &Stage, footprint: &dyn Fn(&str) -> Vec<[i32; 3]>) -> Self {
        if is_reactor(&stage.machine) {
            return Self {
                reactor: true,
                shape: Vec::new(),
                x_lo: -1,
                x_hi: 4,
                z_lo: -1,
                z_hi: 3,
                in0_edge: 1,
                in1_edge: -1,
                out_edge: 4,
                power_z: Some(3),
                flare_y: 1,
            };
        }
        let shape = footprint(&stage.machine);
        let span = |axis: usize| {
            let v = shape.iter().map(|c| c[axis]);
            (v.clone().min().unwrap_or(0), v.max().unwrap_or(0))
        };
        let (x_lo, x_hi) = span(0);
        let (z_lo, z_hi) = span(2);
        let power_z = (stage.machine != SHORE_PUMP).then_some(z_hi + 2);
        let top = shape
            .iter()
            .filter(|c| c[0] == 0 && c[2] == 0)
            .map(|c| c[1])
            .max()
            .unwrap_or(0);
        Self {
            reactor: false,
            in0_edge: edge(&shape, 0, -1),
            in1_edge: edge(&shape, 2, -1),
            out_edge: edge(&shape, 0, 1),
            x_lo,
            x_hi,
            z_lo,
            z_hi: power_z.unwrap_or(z_hi),
            power_z,
            flare_y: top + 1,
            shape,
        }
    }

    pub(super) fn in0_port(&self, h: [i32; 3]) -> [i32; 3] {
        if self.reactor {
            shift(h, [FLUID_IN[0][0], 0, FLUID_IN[0][2]])
        } else {
            shift(h, [self.in0_edge, 0, 0])
        }
    }

    pub(super) fn in1_port(&self, h: [i32; 3]) -> [i32; 3] {
        if self.reactor {
            shift(h, [FLUID_IN[1][0], 0, FLUID_IN[1][2]])
        } else {
            shift(h, [0, 0, self.in1_edge])
        }
    }

    pub(super) fn in1_enter_x(&self) -> i32 {
        if self.reactor {
            3
        } else {
            0
        }
    }

    pub(super) fn out_port(&self, h: [i32; 3], outlet: u8) -> [i32; 3] {
        if self.reactor {
            let off = FLUID_OUT[usize::from(outlet.saturating_sub(1).min(1))];
            shift(h, off)
        } else {
            shift(h, [self.out_edge, 0, 0])
        }
    }

    pub(super) fn exit_dx(&self, outlet: u8) -> i32 {
        if self.reactor {
            FLUID_OUT[usize::from(outlet.saturating_sub(1).min(1))][0]
        } else {
            self.x_hi + 1
        }
    }
}

pub(super) struct Placed {
    pub(super) machines: Vec<(String, [i32; 3])>,
    pub(super) power: Vec<(String, [i32; 3])>,
    pub(super) flares: Vec<(String, [i32; 3])>,
    pub(super) homes: Vec<[i32; 3]>,
    pub(super) bulk: Vec<[i32; 3]>,
    pub(super) vents: Vec<([i32; 3], u8)>,
    pub(super) sources: Vec<([i32; 3], [i32; 3])>,
    pub(super) runs: Vec<PipeRun>,
    pub(super) x_min: i32,
    pub(super) x_max: i32,
    pub(super) z_min: i32,
    pub(super) z_max: i32,
    pub(super) south_bus: i32,
    pub(super) exit_x: i32,
    pub(super) exit_port: [i32; 3],
    pub(super) exit_reactor: bool,
    pub(super) exit_outlet: u8,
    pub(super) exit_head: Vec<[i32; 3]>,
}

impl Placed {
    pub(super) fn shift_by(&mut self, dx: i32, dz: i32) {
        let mv = |p: &mut [i32; 3]| {
            p[0] += dx;
            p[2] += dz;
        };
        self.machines.iter_mut().for_each(|p| mv(&mut p.1));
        self.power.iter_mut().for_each(|p| mv(&mut p.1));
        self.flares.iter_mut().for_each(|p| mv(&mut p.1));
        self.homes.iter_mut().for_each(mv);
        self.bulk.iter_mut().for_each(mv);
        self.vents.iter_mut().for_each(|v| mv(&mut v.0));
        self.sources.iter_mut().for_each(|s| {
            mv(&mut s.0);
            mv(&mut s.1);
        });
        for run in &mut self.runs {
            mv(&mut run.source);
            mv(&mut run.target);
            run.cells.iter_mut().for_each(mv);
        }
        self.exit_head.iter_mut().for_each(mv);
        mv(&mut self.exit_port);
        self.x_min += dx;
        self.x_max += dx;
        self.z_min += dz;
        self.z_max += dz;
        self.south_bus += dz;
        self.exit_x += dx;
    }

    pub(super) fn merge(&mut self, other: Placed) {
        self.machines.extend(other.machines);
        self.power.extend(other.power);
        self.flares.extend(other.flares);
        self.homes.extend(other.homes);
        self.bulk.extend(other.bulk);
        self.vents.extend(other.vents);
        self.sources.extend(other.sources);
        self.runs.extend(other.runs);
    }
}

pub(super) fn shift(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(super) fn push_line(cells: &mut Vec<[i32; 3]>, from: [i32; 3], to: [i32; 3]) {
    let mut cur = from;
    if cells.last() != Some(&cur) {
        cells.push(cur);
    }
    while cur != to {
        for i in 0..3 {
            cur[i] += (to[i] - cur[i]).signum();
        }
        cells.push(cur);
    }
}
