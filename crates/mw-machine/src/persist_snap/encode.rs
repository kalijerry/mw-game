//! 机器快照的紧凑编码：与 `persist.rs` 逐字节一致，但借用共享物品键表且复用单份暂存缓冲。

use super::RawMachine;
use crate::recipe::{FluidId, ItemId, Mode};
use crate::state::SlotState;
use crate::turn::PowerClass;

const MACHINE_VERSION: u8 = 1;

#[inline]
fn put_u8(b: &mut Vec<u8>, v: u8) {
    b.push(v);
}
#[inline]
fn put_u32(b: &mut Vec<u8>, v: u32) {
    b.extend_from_slice(&v.to_le_bytes());
}
#[inline]
fn put_u64(b: &mut Vec<u8>, v: u64) {
    b.extend_from_slice(&v.to_le_bytes());
}
#[inline]
fn put_str(b: &mut Vec<u8>, s: &str) {
    put_u32(b, s.len() as u32);
    b.extend_from_slice(s.as_bytes());
}
#[inline]
fn put_mode(b: &mut Vec<u8>, m: Mode) {
    put_u64(b, m.duration_ms);
    put_u64(b, m.power);
}

fn put_items(b: &mut Vec<u8>, names: &[String], items: &[(ItemId, u32)]) {
    let count = items
        .iter()
        .filter(|&&(i, _)| (i as usize) < names.len())
        .count();
    put_u32(b, count as u32);
    for &(i, n) in items {
        if let Some(name) = names.get(i as usize) {
            put_str(b, name);
            put_u32(b, n);
        }
    }
}

fn put_slots(b: &mut Vec<u8>, names: &[String], slots: &[SlotState]) {
    let count = slots
        .iter()
        .filter(|s| (s.item as usize) < names.len())
        .count();
    put_u32(b, count as u32);
    for s in slots {
        if let Some(name) = names.get(s.item as usize) {
            put_str(b, name);
            put_u32(b, s.count);
            put_u32(b, s.reserved);
            put_u32(b, s.cap);
        }
    }
}

fn put_fluids(b: &mut Vec<u8>, v: &[(FluidId, u32)]) {
    put_u32(b, v.len() as u32);
    for &(f, ml) in v {
        put_u32(b, f);
        put_u32(b, ml);
    }
}

fn put_tanks(b: &mut Vec<u8>, v: &[Option<(FluidId, u32)>]) {
    put_u32(b, v.len() as u32);
    for t in v {
        match t {
            None => put_u8(b, 0),
            Some((f, ml)) => {
                put_u8(b, 1);
                put_u32(b, *f);
                put_u32(b, *ml);
            }
        }
    }
}

pub(super) fn encode_raw(b: &mut Vec<u8>, s: &RawMachine, names: &[String]) {
    put_u8(b, MACHINE_VERSION);
    put_slots(b, names, s.input.as_slice());
    put_slots(b, names, s.output.as_slice());
    match &s.order {
        None => put_u8(b, 0),
        Some((recipe, remaining, mode)) => {
            put_u8(b, 1);
            put_u32(b, recipe.id);
            put_u8(b, recipe.min_tier);
            put_items(b, names, &recipe.inputs);
            put_items(b, names, &recipe.outputs);
            put_u32(b, recipe.modes.len() as u32);
            for m in &recipe.modes {
                put_mode(b, *m);
            }
            put_u64(b, *remaining);
            put_u32(b, *mode as u32);
        }
    }
    put_u32(b, s.batches.len() as u32);
    for batch in s.batches.iter() {
        put_u64(b, batch.seq);
        put_u32(b, batch.recipe_id);
        put_u8(b, batch.min_tier);
        put_u64(b, batch.progress_ms);
        put_mode(b, batch.mode);
        put_items(b, names, batch.inputs);
        put_items(b, names, batch.outputs);
    }
    put_u64(b, s.next_seq);
    put_u64(b, s.energy_used);
    if let Some((recipe, _, _)) = &s.order {
        put_fluids(b, &recipe.fluids.inputs);
        put_fluids(b, &recipe.fluids.outputs);
        put_u8(b, u8::from(recipe.fluids.source));
    }
    for batch in s.batches.iter() {
        put_fluids(b, batch.fluid_in);
        put_fluids(b, batch.fluid_out);
    }
    put_tanks(b, &s.tanks_in);
    put_tanks(b, &s.tanks_out);
    put_u32(b, s.reserved_out.len() as u32);
    for &n in &s.reserved_out {
        put_u32(b, n);
    }
    if let Some(id) = s.choice {
        put_u8(b, 1);
        put_u32(b, id);
    }
    if s.warm_ms > 0 {
        put_u8(b, 2);
        put_u64(b, s.warm_ms);
    }
    if let Some(since) = s.turn.waited_ms {
        put_u8(b, 3);
        put_u64(b, since);
    }
    if s.turn.class != PowerClass::Normal {
        put_u8(b, 4);
        put_u8(b, s.turn.class.code());
    }
    if s.faces != 0 {
        put_u8(b, 5);
        put_u32(b, u32::from(s.faces));
    }
    if s.warm_odd {
        put_u8(b, 6);
    }
    if s.valve_open {
        put_u8(b, 7);
    }
    if let Some(residue) = s.residue {
        put_u8(b, 8);
        put_u32(b, residue);
    }
    if s.crowded {
        put_u8(b, 9);
    }
    if s.unsteady {
        put_u8(b, 10);
    }
}
