//! 从 `cabin` 拆出：`step_cabin_occupant`、`clamp_bounds`、`dot3` 等。

use super::*;

/// 推进直格舱乘员一个固定物理步（`dt` 秒）。
///
/// # Errors
///
/// 参数非有限、质量/步长非正或法线无效时返回 [`PhysicsError::InvalidValue`]。
pub fn step_cabin_occupant(
    occ: &mut CabinOccupant,
    sample: &FrameSample,
    deck: &CabinDeck,
    overrides: &[MaterialPairOverride],
    wish_tangent_accel: [f64; 3],
    dt: f64,
) -> Result<Option<ContactResult>, PhysicsError> {
    if !dt.is_finite() || dt <= 0.0 {
        return Err(PhysicsError::InvalidValue("物理步长必须为正有限值".into()));
    }
    sample.validate()?;
    if let OccupantMode::Seated { seat_local } = occ.mode {
        occ.pos_local = seat_local;
        occ.vel_local = [0.0; 3];
        occ.on_deck = false;
        occ.last_contact = None;
        return Ok(None);
    }
    let n = unit3(deck.normal_local.map(f64::from))
        .ok_or_else(|| PhysicsError::InvalidValue("甲板法线必须为非零有限向量".into()))?;
    let a_frame = frame_accel(sample, occ.pos_local, occ.vel_local);
    let a_free: [f64; 3] = std::array::from_fn(|i| a_frame[i] + wish_tangent_accel[i]);
    let v_n = dot3(occ.vel_local, n);
    let touching_height = deck.floor_y.is_none_or(|y| occ.pos_local[1] <= y + 1e-6);
    let contacting = deck.contacting && touching_height && v_n <= 1e-9;

    let normal_load = if contacting {
        normal_load_from_accel(occ.mass, a_frame.map(|v| v as f32), n.map(|v| v as f32))?
    } else {
        0.0
    };
    let effective = resolve_material_pair(
        &occ.material,
        occ.material_def,
        &deck.material,
        deck.material_def,
        overrides,
    )?;

    let a_free_t = proj_tangent(a_free, n);
    let ext_t: [f32; 3] = a_free_t.map(|v| (f64::from(occ.mass) * v * dt) as f32);
    let input = ContactInput {
        contacting: contacting && normal_load > 0.0,
        mass: occ.mass,
        dt: dt as f32,
        normal_local: n.map(|v| v as f32),
        normal_load,
        rel_vel_local: occ.vel_local.map(|v| v as f32),
        external_tangent_impulse: ext_t,
        material_a: occ.material.clone(),
        material_b: deck.material.clone(),
        effective,
    };
    let res = solve_contact(&input)?;
    let mass = f64::from(occ.mass);
    if res.state != ContactState::None {
        let fric: [f64; 3] = res.friction_impulse.map(f64::from);
        let v_t = proj_tangent(occ.vel_local, n);
        occ.vel_local = std::array::from_fn(|i| v_t[i] + a_free_t[i] * dt + fric[i] / mass);
        occ.on_deck = true;
    } else {
        occ.vel_local = std::array::from_fn(|i| occ.vel_local[i] + a_free[i] * dt);
        occ.on_deck = false;
    }
    occ.pos_local = std::array::from_fn(|i| occ.pos_local[i] + occ.vel_local[i] * dt);
    if let Some(y) = deck.floor_y {
        if occ.pos_local[1] < y && occ.vel_local[1] <= 0.0 {
            occ.pos_local[1] = y;
            occ.vel_local[1] = 0.0;
            occ.on_deck = true;
        }
    }
    clamp_bounds(occ);
    occ.last_contact = Some(res.clone());
    Ok(Some(res))
}

pub(super) fn clamp_bounds(occ: &mut CabinOccupant) {
    let Some((lo, hi)) = occ.bounds_local else {
        return;
    };
    for i in 0..3 {
        if occ.pos_local[i] < lo[i] {
            occ.pos_local[i] = lo[i];
            if occ.vel_local[i] < 0.0 {
                occ.vel_local[i] = 0.0;
            }
        } else if occ.pos_local[i] > hi[i] {
            occ.pos_local[i] = hi[i];
            if occ.vel_local[i] > 0.0 {
                occ.vel_local[i] = 0.0;
            }
        }
    }
}

pub(super) fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn unit3(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = dot3(v, v).sqrt();
    (len.is_finite() && len > 1e-12).then(|| [v[0] / len, v[1] / len, v[2] / len])
}

pub(super) fn proj_tangent(v: [f64; 3], n: [f64; 3]) -> [f64; 3] {
    let d = dot3(v, n);
    [v[0] - n[0] * d, v[1] - n[1] * d, v[2] - n[2] * d]
}
