//! 从 `decode` 拆出：`read_furnace`、`read_rack`、`decode`。

use super::*;

pub(super) fn read_furnace(r: &mut Reader<'_>) -> Result<SavedFurnace, String> {
    let pos = read_pos(r)?;
    let spec = FurnaceSpec {
        port: default_port(),
        heat_power: r.u64()?,
        stations: r.u32()? as usize,
        brick_every: r.u64()?,
    };
    let recipe = FurnaceRecipe {
        temp_deg: r.u32()?,
        duration_ms: r.u64()?,
        power: r.u64()?,
    };
    if spec.stations == 0 || recipe.duration_ms == 0 {
        return Err("熔炉参数非法".into());
    }
    let target_md = r.u64()?;
    let temp_md = r.u64()?;
    let left = r.u64()?;
    let bricks = r.u32()?;
    let started = r.u64()?;
    let delivered = r.u64()?;
    let anchor = r.u64()?;
    let held_heat = r.u8()? != 0;
    let held_hold = r.u8()? != 0;
    let energy = r.u64()?;
    let run_len = r.u32()? as usize;
    let mut runs = Vec::with_capacity(run_len.min(256));
    let mut held_runs = Vec::with_capacity(run_len.min(256));
    for _ in 0..run_len {
        let progress_ms = r.u64()?;
        let locked_ms = r.u64()?;
        if locked_ms == 0 {
            return Err("熔炉工位耗时不能为零".into());
        }
        runs.push(FurnaceRunState {
            progress_ms,
            locked_ms,
        });
        held_runs.push(r.u8()? != 0);
    }
    Ok(SavedFurnace {
        pos,
        spec,
        recipe,
        state: FurnaceState {
            target_md,
            temp_md,
            left,
            bricks,
            started,
            delivered,
            runs,
            anchor,
            held_heat,
            held_hold,
            held_runs,
            energy,
        },
    })
}

pub(super) fn read_rack(r: &mut Reader<'_>) -> Result<SavedRack, String> {
    let pos = read_pos(r)?;
    let slots = r.u32()? as usize;
    let cool_ms = r.u64()?;
    let cooled = r.u32()?;
    let now = r.u64()?;
    if slots == 0 || cool_ms == 0 {
        return Err("冷却架参数非法".into());
    }
    let l_len = r.u32()? as usize;
    if l_len > slots {
        return Err("冷却架占用格数越界".into());
    }
    let mut left = Vec::with_capacity(l_len);
    for _ in 0..l_len {
        left.push(r.u64()?);
    }
    Ok(SavedRack {
        pos,
        slots,
        cool_ms,
        state: CoolingRackState { left, cooled, now },
    })
}

pub(crate) fn decode(bytes: &[u8]) -> Result<DecodedWorld, String> {
    let mut r = Reader::new(bytes);
    let now_ms = r.u64()?;
    let power_supply = r.u64()?;
    let has_ext = r.u8()?;
    let avail = r.u64()?;
    let granted = r.u64()?;
    let (ext_avail, ext_granted) = match has_ext {
        0 => (None, None),
        1 => (Some(avail), Some(granted)),
        _ => return Err("外部供电标志非法".into()),
    };
    let formed = r.u32()? as usize;
    let tracked = r.u32()? as usize;
    let m_len = r.u32()? as usize;
    let mut machines = Vec::with_capacity(m_len.min(1024));
    for _ in 0..m_len {
        machines.push(read_machine(&mut r)?);
    }
    let f_len = r.u32()? as usize;
    let mut furnaces = Vec::with_capacity(f_len.min(1024));
    for _ in 0..f_len {
        furnaces.push(read_furnace(&mut r)?);
    }
    let r_len = r.u32()? as usize;
    let mut racks = Vec::with_capacity(r_len.min(1024));
    for _ in 0..r_len {
        racks.push(read_rack(&mut r)?);
    }
    if !r.is_empty() {
        return Err("加工机器存档存在多余字节".into());
    }
    Ok(DecodedWorld {
        now_ms,
        power_supply,
        ext_avail,
        ext_granted,
        formed,
        tracked,
        machines,
        furnaces,
        racks,
    })
}
