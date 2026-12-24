//! 联机载具紧凑遥测快照的量化编解码（含可选标记字节共 64 字节，带起飞速度时加 2、带气囊时加 4）。
use mw_fleet::TelemetryView;
use mw_save::{Reader, Writer};

/// 单个 `Some(TelemetryView)` 在线上的字节长度（含 1 字节存在标记，不含起飞速度）。
#[cfg(test)]
pub(super) const TELEMETRY_WIRE_BYTES: usize = 64;

const BIT_STALL: u8 = 1 << 0;
const BIT_CAPSIZE: u8 = 1 << 1;
const BIT_ASLEEP: u8 = 1 << 2;
/// 末尾还有 2 字节起飞速度，只有飞机带。
const BIT_TAKEOFF: u8 = 1 << 3;
/// 末尾还有 4 字节气囊热度和浮重比，只有带气囊的载具带。
const BIT_GAS: u8 = 1 << 4;
const ALL_BITS: u8 = BIT_STALL | BIT_CAPSIZE | BIT_ASLEEP | BIT_TAKEOFF | BIT_GAS;

fn q_u16(v: f32, scale: f32) -> u16 {
    if !v.is_finite() || v <= 0.0 {
        0
    } else {
        (v * scale).round().clamp(0.0, f32::from(u16::MAX)) as u16
    }
}

fn q_i16(v: f32, scale: f32) -> i16 {
    if !v.is_finite() {
        0
    } else {
        (v * scale)
            .round()
            .clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
    }
}

fn put_u16(w: &mut Writer, v: u16) {
    w.u8(v as u8).u8((v >> 8) as u8);
}

fn put_i16(w: &mut Writer, v: i16) {
    put_u16(w, v as u16);
}

fn read_u16(r: &mut Reader<'_>) -> Result<u16, String> {
    Ok(u16::from_le_bytes([r.u8()?, r.u8()?]))
}

fn read_i16(r: &mut Reader<'_>) -> Result<i16, String> {
    Ok(read_u16(r)? as i16)
}

fn put_vec3_i16(w: &mut Writer, v: [f32; 3], scale: f32) {
    for c in v {
        put_i16(w, q_i16(c, scale));
    }
}

fn read_vec3_i16(r: &mut Reader<'_>, scale: f32) -> Result<[f32; 3], String> {
    Ok([
        f32::from(read_i16(r)?) / scale,
        f32::from(read_i16(r)?) / scale,
        f32::from(read_i16(r)?) / scale,
    ])
}

/// 将 [`TelemetryView`] 编码为 63 字节负载（加上外层 `Option` 标记共 64 字节），有起飞速度时再加 2 字节，带气囊时再加 4 字节。
pub(super) fn put_telemetry(w: &mut Writer, t: &TelemetryView) {
    let gas = t.heat > 0.0 || t.buoyant > 0.0;
    let flags = (u8::from(t.stall_warn) * BIT_STALL)
        | (u8::from(t.capsize_warn) * BIT_CAPSIZE)
        | (u8::from(t.asleep) * BIT_ASLEEP)
        | (u8::from(t.takeoff.is_some()) * BIT_TAKEOFF)
        | (u8::from(gas) * BIT_GAS);
    w.u8(flags);
    put_u16(w, q_u16(t.mass, 10.0));
    put_u16(w, q_u16(t.ias, 100.0));
    put_u16(w, q_u16(t.tas, 100.0));
    put_i16(w, q_i16(t.aoa_deg, 100.0));
    put_u16(w, q_u16(t.rho_air, 10_000.0));
    put_u16(w, q_u16(t.draft, 100.0));
    put_i16(w, q_i16(t.freeboard, 100.0));
    put_u16(w, q_u16(t.displacement, 10.0));
    put_u16(w, q_u16(t.flood_pct.clamp(0.0, 1.0), 65_535.0));
    put_u16(w, q_u16(t.flood_mass, 10.0));
    put_i16(w, q_i16(t.gm_transverse, 100.0));
    put_i16(w, q_i16(t.gm_longitudinal, 100.0));
    for p in [t.com, t.col, t.cot, t.cob, t.cod] {
        put_vec3_i16(w, p, 100.0);
    }
    put_u16(w, q_u16(t.total_lift, 2.0));
    put_u16(w, q_u16(t.total_drag, 2.0));
    put_u16(w, q_u16(t.total_thrust, 2.0));
    put_u16(w, q_u16(t.total_buoyancy, 2.0));
    if let Some(v) = t.takeoff {
        put_u16(w, q_u16(v, 100.0));
    }
    if gas {
        put_u16(w, q_u16(t.heat, 10_000.0));
        put_u16(w, q_u16(t.buoyant, 1_000.0));
    }
}

/// 解码 [`put_telemetry`] 写下的负载并校验标志位。
pub(super) fn read_telemetry(r: &mut Reader<'_>) -> Result<TelemetryView, String> {
    let flags = r.u8()?;
    if flags & !ALL_BITS != 0 {
        return Err("遥测告警标记不认识".into());
    }
    let mass = f32::from(read_u16(r)?) / 10.0;
    let ias = f32::from(read_u16(r)?) / 100.0;
    let tas = f32::from(read_u16(r)?) / 100.0;
    let aoa_deg = f32::from(read_i16(r)?) / 100.0;
    let rho_air = f32::from(read_u16(r)?) / 10_000.0;
    let draft = f32::from(read_u16(r)?) / 100.0;
    let freeboard = f32::from(read_i16(r)?) / 100.0;
    let displacement = f32::from(read_u16(r)?) / 10.0;
    let flood_pct = f32::from(read_u16(r)?) / 65_535.0;
    let flood_mass = f32::from(read_u16(r)?) / 10.0;
    let gm_transverse = f32::from(read_i16(r)?) / 100.0;
    let gm_longitudinal = f32::from(read_i16(r)?) / 100.0;
    let com = read_vec3_i16(r, 100.0)?;
    let col = read_vec3_i16(r, 100.0)?;
    let cot = read_vec3_i16(r, 100.0)?;
    let cob = read_vec3_i16(r, 100.0)?;
    let cod = read_vec3_i16(r, 100.0)?;
    let total_lift = f32::from(read_u16(r)?) / 2.0;
    let total_drag = f32::from(read_u16(r)?) / 2.0;
    let total_thrust = f32::from(read_u16(r)?) / 2.0;
    let total_buoyancy = f32::from(read_u16(r)?) / 2.0;
    let takeoff = if flags & BIT_TAKEOFF != 0 {
        Some(f32::from(read_u16(r)?) / 100.0)
    } else {
        None
    };
    let (heat, buoyant) = if flags & BIT_GAS != 0 {
        let heat = f32::from(read_u16(r)?) / 10_000.0;
        (heat, f32::from(read_u16(r)?) / 1_000.0)
    } else {
        (0.0, 0.0)
    };
    Ok(TelemetryView {
        mass,
        ias,
        tas,
        aoa_deg,
        rho_air,
        draft,
        freeboard,
        displacement,
        flood_pct,
        flood_mass,
        gm_transverse,
        gm_longitudinal,
        stall_warn: flags & BIT_STALL != 0,
        capsize_warn: flags & BIT_CAPSIZE != 0,
        asleep: flags & BIT_ASLEEP != 0,
        com,
        col,
        cot,
        cob,
        cod,
        total_lift,
        total_drag,
        total_thrust,
        total_buoyancy,
        takeoff,
        heat,
        buoyant,
    })
}
