//! 旧版玩家分片（`MWPL` 版本 1..=7）的只读迁移解码：
//! 读入 `survival` 与 `creative` 两份背包后，**以生存那份为准**，
//! 创造那份里的物品按生存背包自身堆叠上限尝试放入空位或同类未满堆，放不下/多余物品丢弃。

use super::codec::{read_pos, validate, MAIN_DIMENSION, MAX_ADVANCEMENTS, MAX_AT, MAX_STATS};
use crate::{armor_wire, grid_wire, inventory, Mode, PlayerState, Respawn};
use mw_items::{save::merge_legacy_creative, ItemRegistry, PlayerProgress};
use mw_save::Reader;
use mw_session::PlayerId;

#[allow(clippy::too_many_arguments)]
pub(super) fn decode_legacy(
    r: &mut Reader<'_>,
    reg: &ItemRegistry,
    version: u32,
    player: PlayerId,
    revision: u64,
    position: [f64; 3],
    yaw: f32,
    pitch: f32,
    respawn: Option<Respawn>,
    health: u32,
    air_ms: u32,
    diet: Vec<u8>,
    mode: Mode,
) -> Result<PlayerState, String> {
    let mut survival = inventory::read(r, reg)?;
    let mut creative = inventory::read(r, reg)?;
    let dimension = if version >= 2 {
        r.str()?.to_owned()
    } else {
        MAIN_DIMENSION.to_owned()
    };
    let mut at = Vec::new();
    if version >= 3 {
        let n = r.u32()? as usize;
        if n > MAX_AT {
            return Err("玩家各维度的上次位置超限".into());
        }
        for _ in 0..n {
            let name = r.str()?.to_owned();
            at.push((name, read_pos(r)?));
        }
    }
    if version >= 4 {
        grid_wire::read(r, reg, &mut survival)?;
        grid_wire::read(r, reg, &mut creative)?;
    }
    if version >= 5 {
        armor_wire::read(r, reg, &mut survival)?;
        armor_wire::read(r, reg, &mut creative)?;
    }
    let progress = if version >= 6 {
        PlayerProgress {
            xp: r.u64()?,
            total_xp_earned: r.u64()?,
            ench_nonce: r.u64()?,
        }
    } else {
        PlayerProgress::default()
    };
    let (mut journal_rev, mut stats, mut advancements) = (None, Vec::new(), Vec::new());
    if version >= 7 {
        let jr = r.u64()?;
        if jr == 0 || jr > revision {
            return Err("玩家日志修订无效".into());
        }
        let s = r.bytes()?;
        if s.len() > MAX_STATS {
            return Err("玩家统计账本超限".into());
        }
        let a = r.bytes()?;
        if a.len() > MAX_ADVANCEMENTS {
            return Err("玩家进度账本超限".into());
        }
        journal_rev = (jr != revision).then_some(jr);
        stats = s.to_owned();
        advancements = a.to_owned();
    }
    if !r.is_empty() {
        return Err("玩家分片含多余字节".into());
    }
    let inv = merge_legacy_creative(reg, survival, &creative);
    let state = PlayerState {
        player,
        revision,
        position,
        yaw,
        pitch,
        respawn,
        mode,
        inv,
        health,
        air_ms,
        diet,
        dimension,
        at,
        progress,
        stats,
        advancements,
        journal_rev,
        bound_chest: Default::default(),
    };
    validate(&state)?;
    Ok(state)
}
