//! 从 `persist` 拆出：`decode_machine`、`persist_machines_save`、`entries`。

use super::*;

pub(super) fn decode_machine(bytes: &[u8], names: &dyn ItemNames) -> Result<MachineState, String> {
    let mut r = Reader::new(bytes);
    if r.u8()? != VERSION {
        return Err("机器状态版本不认识".into());
    }
    let input = get_slots(&mut r, names)?;
    let output = get_slots(&mut r, names)?;
    let order = if r.u8()? == 1 {
        let (id, min_tier) = (r.u32()?, r.u8()?);
        let inputs = get_items(&mut r, names)?;
        let outputs = get_items(&mut r, names)?;
        let modes = (0..r.u32()?)
            .map(|_| get_mode(&mut r))
            .collect::<Result<Vec<_>, _>>()?;
        Some(OrderState {
            recipe: Recipe {
                id,
                min_tier,
                inputs,
                outputs,
                fluids: Default::default(),
                modes,
            },
            remaining: r.u64()?,
            mode: r.u32()? as usize,
        })
    } else {
        None
    };
    let mut batches = Vec::new();
    for _ in 0..r.u32()? {
        let (seq, recipe_id, min_tier, progress_ms) = (r.u64()?, r.u32()?, r.u8()?, r.u64()?);
        let mode = get_mode(&mut r)?;
        batches.push(Batch {
            seq,
            recipe_id,
            min_tier,
            mode,
            progress_ms,
            inputs: get_items(&mut r, names)?,
            outputs: get_items(&mut r, names)?,
            fluid_in: vec![],
            fluid_out: vec![],
        });
    }
    let (next_seq, energy_used) = (r.u64()?, r.u64()?);
    let mut order = order;
    let tail = fluid_codec::get_section(&mut r, &mut order, &mut batches)?;
    let mut choice = None;
    let mut warm_ms = 0;
    let mut warm_odd = false;
    let mut valve_open = false;
    let mut faces = 0;
    let mut residue = None;
    let mut crowded = false;
    let mut unsteady = false;
    let mut turn = Turn::default();
    while !r.is_empty() {
        match r.u8()? {
            1 => choice = Some(r.u32()?),
            2 => warm_ms = r.u64()?,
            3 => turn.waited_ms = Some(r.u64()?),
            4 => turn.class = PowerClass::from_code(r.u8()?).ok_or("供电档位非法")?,
            5 => faces = r.u32()? as u16,
            6 => warm_odd = true,
            7 => valve_open = true,
            8 => residue = Some(r.u32()?),
            9 => crowded = true,
            10 => unsteady = true,
            _ => return Err("机器配方选择标记非法".into()),
        }
    }
    if !r.is_empty() {
        return Err("机器状态末尾有多余字节".into());
    }
    Ok(MachineState {
        input,
        output,
        order,
        choice,
        faces,
        batches,
        next_seq,
        energy_used,
        warm_ms,
        warm_odd,
        valve_open,
        residue,
        crowded,
        unsteady,
        tanks_in: tail.0,
        tanks_out: tail.1,
        reserved_out: tail.2,
        turn,
    })
}

impl Persist for MachinesSave<'_> {
    fn domain(&self) -> &'static str {
        MACHINES_DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        encode_entries(&self.entries())
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut parked = Vec::new();
        for (pos, data) in decode_entries(bytes)? {
            parked.push((pos, decode_machine(&data, self.names)?));
        }
        for (pos, state) in parked {
            match self.factory.machines.machine_at(pos) {
                Some(id) => self.factory.plant.machine_mut(id).restore(state),
                None => self.factory.machines.park(pos, state),
            }
        }
        Ok(())
    }
}

impl MachinesSave<'_> {
    /// 每台机器一条 `(位置, 状态字节)`，含停放的。
    pub(crate) fn entries(&self) -> Vec<(BlockPos, Vec<u8>)> {
        let f = &*self.factory;
        let mut entries: Vec<(BlockPos, Vec<u8>)> = f
            .machines
            .positions()
            .into_iter()
            .filter_map(|pos| {
                let id = f.machines.machine_at(pos)?;
                let state = f.plant.machine_state(id);
                Some((pos, encode_machine(&state, self.names)))
            })
            .collect();
        entries.extend(
            f.machines
                .parked()
                .map(|(p, s)| (*p, encode_machine(s, self.names))),
        );
        entries
    }
}
