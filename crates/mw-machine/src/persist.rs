//! Saving machines and power blocks through `mw-save`'s [`Persist`] interface.
//!
//! The factory is rebuilt from the world as chunks load, so saved state cannot be
//! put on machines that do not exist yet. [`MachinesSave::load_state`] parks it by
//! block position; a machine created at that position picks it up. Parked state
//! for chunks that never load again is written back unchanged at the next save.

use crate::factory::Factory;
use crate::fluid_codec;
use crate::machine::Batch;
use crate::recipe::{ItemId, Mode, Recipe};
use crate::state::{ItemNames, MachineState, OrderState, SlotState};
use crate::turn::{PowerClass, Turn};
use mw_save::{decode_entries, encode_entries, Persist, Reader, Writer};
use mw_world::BlockPos;
mod decode_machine_ops;
#[cfg(test)]
use decode_machine_ops::decode_machine;

const VERSION: u8 = 1;

/// Domain for machine inventories, orders and running batches.
pub const MACHINES_DOMAIN: &str = "machines";

fn put_items(w: &mut Writer, names: &dyn ItemNames, items: &[(ItemId, u32)]) {
    let known: Vec<_> = items
        .iter()
        .filter_map(|&(i, n)| names.name(i).map(|s| (s, n)))
        .collect();
    w.u32(known.len() as u32);
    for (name, n) in known {
        w.str(&name).u32(n);
    }
}

fn get_items(r: &mut Reader, names: &dyn ItemNames) -> Result<Vec<(ItemId, u32)>, String> {
    let mut out = Vec::new();
    for _ in 0..r.u32()? {
        let (name, n) = (r.str()?, r.u32()?);
        if let Some(id) = names.id(name) {
            out.push((id, n));
        }
    }
    Ok(out)
}

fn put_slots(w: &mut Writer, names: &dyn ItemNames, slots: &[SlotState]) {
    let known: Vec<_> = slots
        .iter()
        .filter_map(|s| names.name(s.item).map(|n| (n, s)))
        .collect();
    w.u32(known.len() as u32);
    for (name, s) in known {
        w.str(&name).u32(s.count).u32(s.reserved).u32(s.cap);
    }
}

fn get_slots(r: &mut Reader, names: &dyn ItemNames) -> Result<Vec<SlotState>, String> {
    let mut out = Vec::new();
    for _ in 0..r.u32()? {
        let name = r.str()?;
        let (count, reserved, cap) = (r.u32()?, r.u32()?, r.u32()?);
        if let Some(item) = names.id(name) {
            out.push(SlotState {
                item,
                count,
                reserved,
                cap,
            });
        }
    }
    Ok(out)
}

fn put_mode(w: &mut Writer, m: Mode) {
    w.u64(m.duration_ms).u64(m.power);
}

fn get_mode(r: &mut Reader) -> Result<Mode, String> {
    Ok(Mode {
        duration_ms: r.u64()?,
        power: r.u64()?,
    })
}

pub(crate) fn encode_machine(s: &MachineState, names: &dyn ItemNames) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(VERSION);
    put_slots(&mut w, names, &s.input);
    put_slots(&mut w, names, &s.output);
    match &s.order {
        None => {
            w.u8(0);
        }
        Some(o) => {
            w.u8(1).u32(o.recipe.id).u8(o.recipe.min_tier);
            put_items(&mut w, names, &o.recipe.inputs);
            put_items(&mut w, names, &o.recipe.outputs);
            w.u32(o.recipe.modes.len() as u32);
            for m in &o.recipe.modes {
                put_mode(&mut w, *m);
            }
            w.u64(o.remaining).u32(o.mode as u32);
        }
    }
    w.u32(s.batches.len() as u32);
    for b in &s.batches {
        w.u64(b.seq)
            .u32(b.recipe_id)
            .u8(b.min_tier)
            .u64(b.progress_ms);
        put_mode(&mut w, b.mode);
        put_items(&mut w, names, &b.inputs);
        put_items(&mut w, names, &b.outputs);
    }
    w.u64(s.next_seq).u64(s.energy_used);
    fluid_codec::put_section(&mut w, s);
    // Only written when pinned, so saves of unpinned machines stay readable by older builds.
    if let Some(id) = s.choice {
        w.u8(1).u32(id);
    }
    // 升温状态只在非零时写，标记 2；放在选择之后。
    if s.warm_ms > 0 {
        w.u8(2).u64(s.warm_ms);
    }
    // 排队时刻与非默认档位，标记 3、4。
    if let Some(since) = s.turn.waited_ms {
        w.u8(3).u64(since);
    }
    if s.turn.class != PowerClass::Normal {
        w.u8(4).u8(s.turn.class.code());
    }
    // 面的进出设置只在改过时写，标记 5。
    if s.faces != 0 {
        w.u8(5).u32(u32::from(s.faces));
    }
    // 降温余出的半毫秒位，标记 6；受控阀门手动开启，标记 7。
    if s.warm_odd {
        w.u8(6);
    }
    if s.valve_open {
        w.u8(7);
    }
    // 反应釜残料，标记 8。
    if let Some(residue) = s.residue {
        w.u8(8).u32(residue);
    }
    // 隔离区太挤，标记 9。
    if s.crowded {
        w.u8(9);
    }
    // 附近有热源，标记 10。
    if s.unsteady {
        w.u8(10);
    }
    w.finish()
}

/// Saves every machine in a factory, by block position.
pub struct MachinesSave<'a> {
    pub factory: &'a mut Factory,
    pub names: &'a dyn ItemNames,
}

#[cfg(test)]
mod tests;
