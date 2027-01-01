//! 方向性水动力阻力。

use super::faces::Skin;
use super::*;

/// 施加方向性水动力阻力（法向压差阻 + 切向表面摩阻 + 龙骨侧向抗横漂）。
pub(crate) fn apply_water_drag(f: &mut Frame, skin: &Skin, rho_water: f32, dt: f32, tune: &Tune) {
    if !f.near_water() || rho_water <= 0.0 || dt <= 0.0 || skin.is_empty() {
        return;
    }
    if f.water().waves.is_none()
        && f.velocity.length_squared() < 1e-5
        && f.spin.length_squared() < 1e-5
    {
        return;
    }
    let normals: [Vector; 6] =
        DIRS.map(|d| f.turn(Vector::new(d[0] as f32, d[1] as f32, d[2] as f32)));
    let mut wet_count = 0.0f32;
    skin.visit(f, |patch, wet| {
        if wet > 0.0 {
            wet_count += patch.count;
        }
    });
    if wet_count == 0.0 {
        return;
    }
    let share = (dt * wet_count).max(1e-6);
    let mut pushes = Vec::new();
    skin.visit_flow(f, |patch, wet, orbital| {
        if wet <= 0.0 {
            return;
        }
        let p = f.out(patch.at);
        let v_rel = f.velocity_at(p) - orbital;
        if v_rel.length_squared() < 1e-6 {
            return;
        }
        let n = normals[patch.dir as usize];
        let lat = if patch.dir / 2 == 0 {
            KEEL_LATERAL_GAIN
        } else {
            1.0
        };
        let into = v_rel.dot(n);
        if into > 0.0 {
            let mag = 0.5 * rho_water * wet * lat * into * into * patch.water_cd
                + tune.water_damp * wet * into * lat * patch.area;
            let cap = patch.count * f.heft(p, n) * into * DRAG_STABILITY_FRACTION / share;
            pushes.push((n * -mag.min(cap), p));
        }
        let v_tan = v_rel - n * into;
        let vt = v_tan.length();
        if vt > 1e-4 {
            let tan_dir = v_tan / vt;
            let mag = 0.5 * rho_water * wet * SKIN_FRICTION_CD * vt * vt
                + tune.water_damp * 0.25 * wet * vt;
            let cap = patch.count * f.heft(p, tan_dir) * vt * DRAG_STABILITY_FRACTION / share;
            pushes.push((tan_dir * -(mag * patch.area).min(cap), p));
        }
    });
    for (force, p) in pushes {
        f.push_drag(force, p);
    }
}
