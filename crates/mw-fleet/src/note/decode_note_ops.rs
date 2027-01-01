//! 从 `note` 拆出：`decode_note`。

use super::*;

/// 解码载具附加数据。若不是载具空间返回 `Ok(None)`；若损坏或版本未知返回 `Err`。
pub fn decode_note(bytes: &[u8]) -> Result<Option<VehicleNote>, String> {
    let mut r = Reader::new(bytes);
    if !r.str().is_ok_and(|m| m == MARK) {
        return Ok(None);
    }
    let version = r.u8()?;
    if version != FORMAT_V1 && version != NOTE_VERSION {
        return Err(format!("载具存档的格式版本 {version} 不认识"));
    }
    let heading = *Heading::ALL
        .get(usize::from(r.u8()?))
        .ok_or("载具朝向不对")?;
    let mut v = [0.0; 13];
    for slot in &mut v {
        *slot = f64::from_bits(r.u64()?);
        if !slot.is_finite() {
            return Err("载具姿态不是有限数".into());
        }
    }
    let [x, y, z, a, b, c, d, vx, vy, vz, sx, sy, sz] = v;
    let q_norm = a * a + b * b + c * c + d * d;
    if !q_norm.is_finite() || q_norm <= 1e-12 {
        return Err("载具朝向四元数非法".into());
    }
    let (time_ms, dim, controls) = if version == NOTE_VERSION {
        let t = r.u64()?;
        let dim_str = r.str()?.to_owned();
        let throttle = read_finite_f32(&mut r, "油门")?;
        let steer = read_finite_f32(&mut r, "转向")?;
        let lift = read_finite_f32(&mut r, "升降")?;
        let brake = read_flag(&mut r, "刹车")?;
        let manned = read_flag(&mut r, "在座")?;
        (
            Some(t),
            (!dim_str.is_empty()).then_some(dim_str),
            Controls {
                throttle: throttle.clamp(-1.0, 1.0),
                steer: steer.clamp(-1.0, 1.0),
                lift: lift.clamp(-1.0, 1.0),
                brake,
                manned,
            },
        )
    } else {
        (None, None, Controls::default())
    };
    let flood_len = r.u32()? as usize;
    if flood_len > bytes.len() / 4 {
        return Err("载具进水条目计数超限".into());
    }
    let mut memory = Memory {
        controls,
        wheels: Vec::new(),
        flood: Vec::with_capacity(flood_len),
        heat: 0.0,
        breached: Vec::new(),
        ..Memory::default()
    };
    for _ in 0..flood_len {
        let f = f32::from_bits(r.u32()?);
        if !f.is_finite() || !(0.0..=1.0).contains(&f) {
            return Err("载具进水值非法".into());
        }
        memory.flood.push(f);
    }
    if version == NOTE_VERSION {
        let wheel_len = r.u32()? as usize;
        if wheel_len > bytes.len() / 24 {
            return Err("载具车轮条目计数超限".into());
        }
        memory.wheels.reserve(wheel_len);
        for _ in 0..wheel_len {
            let cell = [r.i32()?, r.i32()?, r.i32()?];
            let droop = read_finite_f32(&mut r, "悬挂行程")?;
            let steer = read_finite_f32(&mut r, "车轮转向")?;
            let roll = read_finite_f32(&mut r, "车轮滚动")?;
            let ground = read_flag(&mut r, "车轮接地")?;
            let slip = read_finite_f32(&mut r, "车轮打滑")?;
            memory
                .wheels
                .push(Wheel::restored(cell, droop, steer, roll, ground, slip));
        }
    }
    let extensions = if version == NOTE_VERSION {
        r.bytes()?.to_vec()
    } else {
        Vec::new()
    };
    memory.hydraulics = hydraulics::read(&extensions)?;
    if let Some((heat, breached)) = state::extract_state(&extensions)? {
        (memory.heat, memory.breached) = (heat, breached);
    }
    if !r.is_empty() {
        return Err("载具存档末尾有多余字节".into());
    }
    Ok(Some(VehicleNote {
        version,
        heading,
        pose: Pose {
            at: [x, y, z],
            turn: Quat([a, b, c, d]),
            velocity: [vx, vy, vz],
            spin: [sx, sy, sz],
        },
        memory,
        time_ms,
        dim,
        extensions,
    }))
}
