//! 从 `shell` 拆出：`build_loads`、`unit_i8_vec`、`cell_center` 等。

use super::*;

pub(crate) fn build_loads(
    req: &LoadRequest<'_>,
    weighted: &[(LocalCell, f32)],
    topology: &ArmorTopology,
    state: &ArmorState,
    tuning: &ArmorTuning,
) -> Vec<DecomposedLoad> {
    if matches!(req.impact.kind, ShellKind::Ap) {
        let impulse = if req.ricochet {
            let mag = req.impact.impulse_mag
                * req.incidence_cos
                * (1.0 + req.strip.armor_def.ricochet_restitution);
            scale3(req.hit_normal, -mag)
        } else {
            scale3(req.dir, req.impact.impulse_mag)
        };
        let basis = ImpulseBasis {
            cell: req.cell,
            at_local: req.at_local,
            center_of_mass: req.center_of_mass,
            axis: req.strip.axis,
            normal: req.strip.plate_normal,
        };
        return vec![decompose_impulse(
            basis,
            impulse,
            req.impact.contact_duration_s,
            tuning,
        )];
    }

    let tang = sub3(
        req.dir,
        scale3(req.hit_normal, dot3(req.dir, req.hit_normal)),
    );
    let shear_dir = normalize3(tang).unwrap_or_else(|| unit_i8_vec(req.strip.axis.unit_vec()));
    weighted
        .iter()
        .copied()
        .filter_map(|(cell, weight)| {
            let strip = topology.strip(topology.strip_at(cell)?)?;
            let cell_n = surface_normal(cell, strip.plate_normal, state);
            let c_pos = cell_center(cell);
            let dir = if matches!(req.impact.kind, ShellKind::He) {
                if cell == req.cell {
                    scale3(req.hit_normal, -1.0)
                } else if dot3(sub3(c_pos, req.at_local), cell_n) >= 0.0 {
                    cell_n
                } else {
                    scale3(cell_n, -1.0)
                }
            } else {
                let proj = sub3(shear_dir, scale3(cell_n, dot3(shear_dir, cell_n)));
                normalize3(proj).unwrap_or_else(|| unit_i8_vec(strip.axis.unit_vec()))
            };
            let at_local = if cell == req.cell {
                req.at_local
            } else {
                c_pos
            };
            let basis = ImpulseBasis {
                cell,
                at_local,
                center_of_mass: req.center_of_mass,
                axis: strip.axis,
                normal: strip.plate_normal,
            };
            let impulse = scale3(dir, req.impact.impulse_mag * weight);
            Some(decompose_impulse(
                basis,
                impulse,
                req.impact.contact_duration_s,
                tuning,
            ))
        })
        .collect()
}

pub(crate) fn unit_i8_vec(v: [i8; 3]) -> [f32; 3] {
    [f32::from(v[0]), f32::from(v[1]), f32::from(v[2])]
}

pub(crate) fn cell_center(cell: LocalCell) -> [f32; 3] {
    [
        cell[0] as f32 + 0.5,
        cell[1] as f32 + 0.5,
        cell[2] as f32 + 0.5,
    ]
}

pub(crate) fn surface_normal(
    cell: LocalCell,
    plate_normal: [i8; 3],
    state: &ArmorState,
) -> [f32; 3] {
    state
        .normal_offset(cell)
        .and_then(normalize3)
        .or_else(|| normalize3(unit_i8_vec(plate_normal)))
        .unwrap_or([0.0, 1.0, 0.0])
}

pub(crate) fn is_finite3(v: [f32; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
}

pub(super) fn sanitize3(v: [f32; 3]) -> [f32; 3] {
    if is_finite3(v) {
        v
    } else {
        [0.0; 3]
    }
}

pub(crate) fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn scale3(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub(crate) fn length3(a: [f32; 3]) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

pub(crate) fn normalize3(a: [f32; 3]) -> Option<[f32; 3]> {
    let len = is_finite3(a).then(|| length3(a))?;
    (len.is_finite() && len > 1e-12).then(|| scale3(a, 1.0 / len))
}
