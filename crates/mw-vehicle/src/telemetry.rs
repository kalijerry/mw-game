//! 载具实时遥测快照组装：结合动力学账本、静止几何回退与水动力读数生成 [`Status`]。
use crate::aero::Foil;
use crate::centers::{ForceCenter, ForceLedger, PhysicalCenters, VehicleTelemetry};
use crate::craft::{Craft, Status};
use crate::hydro::HydroStatus;
use crate::tune::Tune;
use mw_physics::{MediumSample, DEFAULT_SEA_AIR_DENSITY};
use rapier3d::prelude::{Rotation, Vector};

/// 失速预警阈值（对应翼型失速混合因子 `foil_coeffs::stall`）。
const STALL_WARN_THRESHOLD: f32 = 0.05;
/// 倾覆预警的最大允许竖直轴投影（`cos(60°) = 0.5`）。
const CAPSIZE_UP_MIN_Y: f32 = 0.5;

/// 组装 [`Status`]，包含全部既有字段、五大物理中心与综合遥测快照。
pub(crate) fn assemble_status(
    craft: &Craft,
    asleep: bool,
    body_com_world: Vector,
    body_vel_world: Vector,
    body_rot: Rotation,
    tune: &Tune,
    med: &MediumSample,
) -> Status {
    let (mut wet, mut all) = (0.0f32, 0.0f32);
    for h in craft.holds.iter().filter(|h| !h.gas) {
        wet += h.flood * h.cells.len() as f32;
        all += h.cells.len() as f32;
    }
    let flood = if all > 0.0 { wet / all } else { 0.0 };
    let weight = craft.mass * tune.gravity;
    let buoyant = if weight > 1e-6 {
        craft.full_lift(med, tune) / weight
    } else {
        0.0
    };
    let com_local: [f32; 3] = craft.center.into();
    let com = ForceCenter::mass_center(com_local, craft.mass);
    let ledger = if asleep {
        ForceLedger::default()
    } else {
        craft.last_ledger
    };
    let static_col = static_col_of(&craft.works.aero.foils);
    let static_cot = static_cot_of(&craft.works.propulsors.props);
    let actual_thrust = ledger.thrust.resolve(ForceCenter::default()).force;
    let body_origin = body_com_world - body_rot * craft.center;
    let cob_fallback = cob_from_hydro(&craft.hydro_status, body_origin, body_rot, com_local);
    let centers = PhysicalCenters {
        com,
        col: ledger.lift.resolve(static_col),
        cot: ledger.thrust.resolve(static_cot),
        cob: ledger.buoyancy.resolve(cob_fallback),
        cod: ledger.drag.resolve(ForceCenter::default()),
    };
    let v_local = body_rot.inverse() * body_vel_world;
    let tas = v_local.length();
    let rho_air = med.air_density.max(0.0) as f32;
    let rho_water = med.water_density.max(0.0) as f32;
    let ias = tas * (rho_air / DEFAULT_SEA_AIR_DENSITY as f32).max(0.0).sqrt();
    let (v_fwd, v_up) = (-v_local.z, v_local.y);
    let aoa_deg = if v_fwd * v_fwd + v_up * v_up > 1e-4 {
        (-v_up).atan2(v_fwd).to_degrees()
    } else {
        0.0
    };
    let static_margin = if centers.col.weight > 0.0 {
        centers.col.pos[2] - com_local[2]
    } else {
        0.0
    };
    let up_world_y = (body_rot * Vector::Y).y;
    let h = &craft.hydro_status;
    let capsize_warn = h.displacement > 1e-3
        && (h.gm_transverse < 0.0 || h.freeboard < 0.0 || up_world_y < CAPSIZE_UP_MIN_Y);
    let flood_pct = if h.displacement > 1e-6 || h.flood_fraction > 0.0 {
        h.flood_fraction.clamp(0.0, 1.0)
    } else {
        flood.clamp(0.0, 1.0)
    };
    let telemetry = VehicleTelemetry {
        ias,
        tas,
        aoa_deg,
        rho_air,
        rho_water,
        altitude: body_com_world.y,
        static_margin,
        draft: h.draft,
        freeboard: h.freeboard,
        displacement: h.displacement,
        flood_pct,
        flood_mass: craft.flood_mass,
        gm_transverse: h.gm_transverse,
        gm_longitudinal: h.gm_longitudinal,
        stall_warn: ledger.max_stall > STALL_WARN_THRESHOLD,
        capsize_warn,
        total_lift: vec_len(centers.col.force),
        total_drag: centers.cod.weight,
        total_thrust: vec_len(actual_thrust),
        total_buoyancy: vec_len(centers.cob.force),
        weight,
        lift_vec: centers.col.force,
        drag_vec: centers.cod.force,
        thrust_vec: actual_thrust,
        buoyancy_vec: centers.cob.force,
    };
    Status {
        mass: craft.mass,
        center: com_local,
        heat: craft.heat,
        buoyant,
        flood,
        takeoff: craft.works.takeoff_speed(craft.mass, tune, med),
        asleep,
        centers,
        telemetry,
    }
}

fn vec_len(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn static_col_of(foils: &[Foil]) -> ForceCenter {
    let mut sum = Vector::ZERO;
    let mut count = 0usize;
    for f in foils.iter().filter(|f| f.normal.y > 0.5) {
        sum += f.at;
        count += 1;
    }
    if count == 0 {
        for f in foils {
            sum += f.at;
            count += 1;
        }
    }
    if count == 0 {
        return ForceCenter::default();
    }
    let n = count as f32;
    ForceCenter {
        pos: (sum / n).into(),
        force: [0.0; 3],
        weight: n,
    }
}

fn static_cot_of(props: &[(Vector, Vector)]) -> ForceCenter {
    if props.is_empty() {
        return ForceCenter::default();
    }
    let mut pos = Vector::ZERO;
    let mut dir = Vector::ZERO;
    for &(at, d) in props {
        pos += at;
        dir += d;
    }
    let n = props.len() as f32;
    ForceCenter {
        pos: (pos / n).into(),
        force: dir.normalize_or_zero().into(),
        weight: n,
    }
}

fn cob_from_hydro(
    h: &HydroStatus,
    body_origin: Vector,
    body_rot: Rotation,
    fallback_com: [f32; 3],
) -> ForceCenter {
    if h.displacement > 1e-6 {
        let local_cob = body_rot.inverse() * (Vector::from(h.buoyancy_center) - body_origin);
        ForceCenter {
            pos: local_cob.into(),
            force: [0.0; 3],
            weight: h.displacement,
        }
    } else {
        ForceCenter {
            pos: fallback_com,
            force: [0.0; 3],
            weight: 0.0,
        }
    }
}
