//! 加工机器、熔炉与冷却架状态的严格二进制解码。

use crate::encode::{SavedFurnace, SavedMachine, SavedRack};
use mw_machine::{
    Batch, CoolingRackState, FluidIo, FurnaceRecipe, FurnaceRunState, FurnaceSpec, FurnaceState,
    MachineState, Mode, OrderState, Recipe, SlotState,
};
use mw_power::Port;
use mw_runtime::Reader;
use mw_world::BlockPos;
mod read_furnace_ops;
pub(crate) use read_furnace_ops::decode;

pub(crate) struct DecodedWorld {
    pub(crate) now_ms: u64,
    pub(crate) power_supply: u64,
    pub(crate) ext_avail: Option<u64>,
    pub(crate) ext_granted: Option<u64>,
    pub(crate) formed: usize,
    pub(crate) tracked: usize,
    pub(crate) machines: Vec<SavedMachine>,
    pub(crate) furnaces: Vec<SavedFurnace>,
    pub(crate) racks: Vec<SavedRack>,
}

pub(crate) fn default_port() -> Port {
    Port {
        node: 7,
        tier: 7,
        width: 255,
        seq: 2,
    }
}

fn read_pos(r: &mut Reader<'_>) -> Result<BlockPos, String> {
    crate::cmd::check_pos(r.pos()?)
}

fn read_pairs(r: &mut Reader<'_>) -> Result<Vec<(u32, u32)>, String> {
    let len = r.u32()? as usize;
    let mut out = Vec::with_capacity(len.min(1024));
    for _ in 0..len {
        out.push((r.u32()?, r.u32()?));
    }
    Ok(out)
}

fn read_recipe(r: &mut Reader<'_>) -> Result<Recipe, String> {
    let id = r.u32()?;
    let min_tier = r.u8()?;
    let inputs = read_pairs(r)?;
    let outputs = read_pairs(r)?;
    let mode_len = r.u32()? as usize;
    let mut modes = Vec::with_capacity(mode_len.min(64));
    for _ in 0..mode_len {
        modes.push(Mode {
            duration_ms: r.u64()?,
            power: r.u64()?,
        });
    }
    let recipe = Recipe {
        id,
        min_tier,
        inputs,
        outputs,
        fluids: FluidIo::default(),
        modes,
    };
    if !recipe.is_valid() {
        return Err("无效配方数据".into());
    }
    Ok(recipe)
}

fn read_slots(r: &mut Reader<'_>) -> Result<Vec<SlotState>, String> {
    let len = r.u32()? as usize;
    let mut out = Vec::with_capacity(len.min(4096));
    for _ in 0..len {
        out.push(SlotState {
            item: r.u32()?,
            count: r.u32()?,
            reserved: r.u32()?,
            cap: r.u32()?,
        });
    }
    Ok(out)
}

fn read_machine(r: &mut Reader<'_>) -> Result<SavedMachine, String> {
    let pos = read_pos(r)?;
    let tier = r.u8()?;
    let slots = r.u32()? as usize;
    let cap = r.u32()?;
    if slots == 0 || cap == 0 || tier > 7 {
        return Err("机器参数非法".into());
    }
    let input = read_slots(r)?;
    let output = read_slots(r)?;
    let order = match r.u8()? {
        0 => None,
        1 => {
            let recipe = read_recipe(r)?;
            let remaining = r.u64()?;
            let mode = r.u32()? as usize;
            if mode >= recipe.modes.len() {
                return Err("配方模式越界".into());
            }
            Some(OrderState {
                recipe,
                remaining,
                mode,
            })
        }
        _ => return Err("订单标志非法".into()),
    };
    let b_len = r.u32()? as usize;
    let mut batches = Vec::with_capacity(b_len.min(256));
    for _ in 0..b_len {
        let (seq, recipe_id, min_tier, duration_ms, power, progress_ms) =
            (r.u64()?, r.u32()?, r.u8()?, r.u64()?, r.u64()?, r.u64()?);
        if duration_ms == 0 {
            return Err("运行批次耗时不能为零".into());
        }
        let inputs = read_pairs(r)?;
        let outputs = read_pairs(r)?;
        batches.push(Batch {
            seq,
            recipe_id,
            min_tier,
            mode: Mode { duration_ms, power },
            progress_ms,
            inputs,
            outputs,
            fluid_in: Vec::new(),
            fluid_out: Vec::new(),
        });
    }
    let next_seq = r.u64()?;
    let energy_used = r.u64()?;
    Ok(SavedMachine {
        pos,
        tier,
        slots,
        cap,
        state: MachineState {
            input,
            output,
            order,
            choice: None,
            faces: 0,
            batches,
            next_seq,
            energy_used,
            warm_ms: 0,
            warm_odd: false,
            residue: None,
            crowded: false,
            unsteady: false,
            valve_open: false,
            tanks_in: Vec::new(),
            tanks_out: Vec::new(),
            reserved_out: Vec::new(),
            turn: Default::default(),
        },
    })
}
