//! 递归排布一条流体线和它的各级支线，生成零冲突管路与附件位置。

use super::model::{push_line, shift, LineSpec, Metrics, Placed};
use super::PipeRun;
use crate::fluid::chain::Stage;
use crate::fluid::layout::FREE_SOURCE;
use crate::fluid::reactor::parts;
use crate::fluid::FLARE;

pub(super) fn place_line(
    spec: &LineSpec<'_>,
    footprint: &dyn Fn(&str) -> Vec<[i32; 3]>,
    cable_of: &dyn Fn(&str) -> &'static str,
) -> Placed {
    let metrics: Vec<Metrics> = spec
        .stages
        .iter()
        .map(|s| Metrics::of(s, footprint))
        .collect();
    let any_reactor = metrics.iter().any(|m| m.reactor);
    let north_bus = if any_reactor {
        metrics.iter().map(|m| m.z_lo).min().unwrap_or(0).min(-1) - 2
    } else {
        metrics.iter().map(|m| m.z_lo).min().unwrap_or(0) - 2
    };
    let south_bus = metrics.iter().map(|m| m.z_hi).max().unwrap_or(0) + 1;
    let mut out = Placed {
        machines: Vec::new(),
        power: Vec::new(),
        flares: Vec::new(),
        homes: Vec::new(),
        bulk: Vec::new(),
        vents: Vec::new(),
        sources: Vec::new(),
        runs: Vec::new(),
        x_min: i32::MAX,
        x_max: i32::MIN,
        z_min: north_bus,
        z_max: south_bus,
        south_bus,
        exit_x: 0,
        exit_port: [0, 0, 0],
        exit_reactor: false,
        exit_outlet: spec.outlet,
        exit_head: Vec::new(),
    };
    let mut cursor_x = 0;
    let mut row_homes = Vec::with_capacity(spec.stages.len());
    let mut row_xmax = Vec::with_capacity(spec.stages.len());
    for (j, (stage, m)) in spec.stages.iter().zip(&metrics).enumerate() {
        let mut branch = spec
            .branches
            .iter()
            .find(|(idx, _)| *idx == j)
            .map(|(_, b)| place_line(b, footprint, cable_of));
        let mut loc_xmin = m.x_lo;
        let mut loc_xmax = m.x_hi;
        if !m.reactor && j > 0 {
            loc_xmin = loc_xmin.min(m.in0_edge - 1);
        }
        if !m.reactor {
            loc_xmax = loc_xmax.max(m.x_hi + 1);
        }
        let in1_dx = m.in1_enter_x();
        if let Some(b) = &branch {
            loc_xmin = loc_xmin.min(in1_dx - b.exit_x + b.x_min);
            loc_xmax = loc_xmax.max(in1_dx).max(in1_dx - b.exit_x + b.x_max);
        }
        let hx = cursor_x - loc_xmin;
        let h = [hx, 0, 0];
        if let Some(mut b) = branch.take() {
            let dz = (north_bus - 2) - b.south_bus;
            b.shift_by(hx + in1_dx - b.exit_x, dz);
            out.z_min = out.z_min.min(b.z_min);
            out.x_min = out.x_min.min(b.x_min);
            out.x_max = out.x_max.max(b.x_max);
            let mut cells = b.exit_head.clone();
            let target = m.in1_port(h);
            let drop_to = if m.reactor {
                [hx + 3, 0, -1]
            } else {
                [hx, 0, m.in1_edge - 1]
            };
            push_line(&mut cells, [hx + in1_dx, 0, b.south_bus], drop_to);
            let run = PipeRun {
                source: b.exit_port,
                target,
                cells,
                source_outlet: b.exit_outlet,
                target_inlet: 2,
                source_is_reactor: b.exit_reactor,
                target_is_reactor: m.reactor,
            };
            out.merge(b);
            out.runs.push(run);
        }
        row_homes.push(h);
        row_xmax.push(hx + loc_xmax);
        out.x_min = out.x_min.min(hx + loc_xmin);
        out.x_max = out.x_max.max(hx + loc_xmax);
        out.z_min = out.z_min.min(m.z_lo);
        out.z_max = out.z_max.max(m.z_hi);
        emit_stage(stage, m, h, cable_of, &mut out);
        let next_reactor = metrics.get(j + 1).is_some_and(|n| n.reactor);
        let pad = if m.reactor || next_reactor { 4 } else { 2 };
        cursor_x = hx + loc_xmax + pad;
    }
    for j in 0..spec.stages.len().saturating_sub(1) {
        let (ma, mb) = (&metrics[j], &metrics[j + 1]);
        let (ha, hb) = (row_homes[j], row_homes[j + 1]);
        let x_gap = row_xmax[j] + 2;
        let run = link_stages(
            (ma, ha, spec.stages[j].feed),
            (mb, hb),
            (x_gap, north_bus, south_bus),
        );
        out.runs.push(run);
    }
    out.homes.extend(row_homes.iter().copied());
    let last = spec.stages.len() - 1;
    let (ml, hl) = (&metrics[last], row_homes[last]);
    out.exit_x = hl[0] + ml.exit_dx(spec.outlet);
    out.exit_port = ml.out_port(hl, spec.outlet);
    out.exit_reactor = ml.reactor;
    out.exit_head = exit_stem(ml, hl, spec.outlet, south_bus);
    out
}

fn emit_stage(
    stage: &Stage,
    m: &Metrics,
    h: [i32; 3],
    cable_of: &dyn Fn(&str) -> &'static str,
    out: &mut Placed,
) {
    if m.reactor {
        for (k, d) in parts(&stage.machine) {
            out.machines.push((k, shift(h, d)));
        }
        let cable = cable_of(&stage.machine);
        out.power.push((cable.to_owned(), shift(h, [0, 0, 2])));
        let src = shift(h, [0, 0, 3]);
        out.power.push((FREE_SOURCE.to_owned(), src));
        out.sources.push((h, src));
        if let Some(outlet) = stage.vent {
            let ox = i32::from(outlet.clamp(1, 2));
            let pipe = shift(h, [ox, 1, 1]);
            out.flares.push((FLARE.to_owned(), shift(h, [ox, 1, 2])));
            out.flares.push(("fluid_pipe".to_owned(), pipe));
            out.vents.push((pipe, 1));
        }
        return;
    }
    out.machines.push((stage.machine.clone(), h));
    for &c in m.shape.iter().filter(|&&c| c != [0, 0, 0]) {
        out.bulk.push(shift(h, c));
    }
    if let Some(pz) = m.power_z {
        let cable = cable_of(&stage.machine);
        out.power.push((cable.to_owned(), shift(h, [0, 0, pz - 1])));
        let src = shift(h, [0, 0, pz]);
        out.power.push((FREE_SOURCE.to_owned(), src));
        out.sources.push((h, src));
    }
    if let Some(outlet) = stage.vent {
        // 火炬放在南面电缆上方，保留北面整格通路与头顶空间给玩家/代玩开窗。
        let pipe = shift(h, [0, m.flare_y, 0]);
        out.flares
            .push((FLARE.to_owned(), shift(h, [0, m.flare_y, 1])));
        out.flares.push(("fluid_pipe".to_owned(), pipe));
        out.vents.push((pipe, outlet));
    }
}

fn exit_stem(m: &Metrics, h: [i32; 3], outlet: u8, south_bus: i32) -> Vec<[i32; 3]> {
    let mut cells = Vec::new();
    let out_p = m.out_port(h, outlet);
    let sx = h[0] + m.exit_dx(outlet);
    if m.reactor {
        push_line(&mut cells, [sx, 0, 2], [sx, 0, south_bus]);
    } else {
        push_line(&mut cells, [out_p[0] + 1, 0, 0], [sx, 0, 0]);
        push_line(&mut cells, [sx, 0, 0], [sx, 0, south_bus]);
    }
    cells
}

fn link_stages(
    (ma, ha, outlet): (&Metrics, [i32; 3], u8),
    (mb, hb): (&Metrics, [i32; 3]),
    (x_gap, north_bus, south_bus): (i32, i32, i32),
) -> PipeRun {
    let source = ma.out_port(ha, outlet);
    let target = mb.in0_port(hb);
    let mut cells = Vec::new();
    if !ma.reactor && !mb.reactor {
        push_line(&mut cells, [source[0] + 1, 0, 0], [target[0] - 1, 0, 0]);
    } else if !ma.reactor && mb.reactor {
        let start = [source[0] + 1, 0, 0];
        push_line(&mut cells, start, [x_gap, 0, 0]);
        push_line(&mut cells, [x_gap, 0, 0], [x_gap, 0, north_bus]);
        push_line(&mut cells, [x_gap, 0, north_bus], [hb[0] + 1, 0, north_bus]);
        push_line(&mut cells, [hb[0] + 1, 0, north_bus], [hb[0] + 1, 0, -2]);
    } else {
        let mut stem = exit_stem(ma, ha, outlet, south_bus);
        let sx = stem.last().expect("出口管非空")[0];
        cells.append(&mut stem);
        push_line(&mut cells, [sx, 0, south_bus], [x_gap, 0, south_bus]);
        if mb.reactor {
            push_line(&mut cells, [x_gap, 0, south_bus], [x_gap, 0, north_bus]);
            push_line(&mut cells, [x_gap, 0, north_bus], [hb[0] + 1, 0, north_bus]);
            push_line(&mut cells, [hb[0] + 1, 0, north_bus], [hb[0] + 1, 0, -2]);
        } else {
            push_line(&mut cells, [x_gap, 0, south_bus], [x_gap, 0, 0]);
            push_line(&mut cells, [x_gap, 0, 0], [target[0] - 1, 0, 0]);
        }
    }
    PipeRun {
        source,
        target,
        cells,
        source_outlet: outlet,
        target_inlet: 1,
        source_is_reactor: ma.reactor,
        target_is_reactor: mb.reactor,
    }
}
