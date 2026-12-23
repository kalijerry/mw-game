//! [`VaultOp::CraftRecipe`]（tag 10）与 [`VaultOp::ChainCraft`]（tag 11）的字节编解码与载荷边界校验。

use mw_save::{Reader, Writer};

use crate::craft_op::{MAX_CHAIN_STEPS, MAX_CRAFT_BATCHES, MAX_TOTAL_RUNS};
use crate::VaultOp;

const MAX_RECIPE_ID: usize = 128;

fn read_recipe_id(r: &mut Reader<'_>) -> Result<String, String> {
    let raw = r.bytes()?;
    if raw.is_empty() || raw.len() > MAX_RECIPE_ID {
        return Err("配方标识长度超限".into());
    }
    String::from_utf8(raw.to_vec()).map_err(|e| e.to_string())
}

fn read_flag(r: &mut Reader<'_>) -> Result<bool, String> {
    match r.u32()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("布尔标志值非法".into()),
    }
}

pub(crate) fn encode_craft_recipe(
    w: &mut Writer,
    recipe_id: &str,
    batches: u32,
    pull_player: bool,
) {
    w.u32(10)
        .bytes(recipe_id.as_bytes())
        .u32(batches)
        .u32(u32::from(pull_player));
}

pub(crate) fn encode_chain_craft(w: &mut Writer, steps: &[(String, u32)], pull_player: bool) {
    w.u32(11).u32(steps.len() as u32);
    for (rid, runs) in steps {
        w.bytes(rid.as_bytes()).u32(*runs);
    }
    w.u32(u32::from(pull_player));
}

pub(crate) fn decode_craft_recipe(r: &mut Reader<'_>) -> Result<VaultOp, String> {
    let recipe_id = read_recipe_id(r)?;
    let batches = r.u32()?;
    if batches == 0 || batches > MAX_CRAFT_BATCHES {
        return Err("终端合成批次数超限".into());
    }
    Ok(VaultOp::CraftRecipe {
        recipe_id,
        batches,
        pull_player: read_flag(r)?,
    })
}

pub(crate) fn decode_chain_craft(r: &mut Reader<'_>) -> Result<VaultOp, String> {
    let n = r.u32()? as usize;
    if n == 0 || n > MAX_CHAIN_STEPS {
        return Err("终端连锁步骤数超限".into());
    }
    let mut steps = Vec::with_capacity(n);
    let mut total = 0u32;
    for _ in 0..n {
        let rid = read_recipe_id(r)?;
        let runs = r.u32()?;
        if runs == 0 || runs > MAX_CRAFT_BATCHES {
            return Err("终端连锁步数次超限".into());
        }
        total = total
            .checked_add(runs)
            .filter(|&t| t <= MAX_TOTAL_RUNS)
            .ok_or_else(|| "终端连锁总次数超限".to_owned())?;
        steps.push((rid, runs));
    }
    Ok(VaultOp::ChainCraft {
        steps,
        pull_player: read_flag(r)?,
    })
}
