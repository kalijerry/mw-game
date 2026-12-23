//! 丢出在实时服上的落地：核对用的掉落域视图，和把生成差量改写成掉落域的文本命令。
//!
//! 实时服的掉落域还没接物品表（`DropsModule` 不带 `ItemRegistry`），键式的生成差量提交不了，
//! 与 `death_scatter` 一样走掉落域现有的文本命令 `spawn`，物品用世界物品表（`items.names`）里的序号。
//! 所以世界没有显式物品表、或被丢的物品不在表里（带附加数据的也不行）时丢出被拒，物品留在身上，一件不丢。
//! 命令里的位置与速度取毫米，与重放时读到的字节一致。

use super::death_scatter::{table_index, DROP_CAP};
use super::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_items::ItemRegistry;
use mw_mod_drops::{DropStack, DropsRead, DropsSnapshot, DropsStage, DROPS_ID};
use std::sync::Arc;

/// 生成核对用的掉落域视图：只回答域修订、剩余容量和堆叠上限。
pub(super) struct SpawnView {
    rev: u64,
    room: u32,
    reg: Arc<ItemRegistry>,
}

impl SpawnView {
    pub(super) fn new(st: &AuthorityState) -> Self {
        let piles = st
            .world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .map_or(DROP_CAP, |(_, s)| s.drop_count);
        Self {
            rev: st.world.revision(DROPS_ID).unwrap_or(0),
            room: DROP_CAP.saturating_sub(piles) as u32,
            reg: st.players.reg.clone(),
        }
    }
}

impl DropsRead for SpawnView {
    fn get(&self, _id: u64) -> Option<DropStack> {
        None
    }

    fn near(&self, _pos: [f64; 3], _r: f32) -> Vec<DropStack> {
        Vec::new()
    }

    fn rev(&self) -> u64 {
        self.rev
    }

    fn room(&self) -> u32 {
        self.room
    }

    fn max_stack(&self, item: &str) -> Option<u32> {
        self.reg.id(item).map(|id| self.reg.max_stack(id))
    }
}

/// 掉落差量对应的世界写入载荷。只有生成、没有取走的差量（丢出、挖掘掉落）改写成一条或多行
/// `spawn` / `spawn_in` 文本命令；其余差量（拾取）按原样编码。在附着空间里丢出的位置已经是空间内的，要带上 `(dim, space_id, frame)`；
/// 站在载具上挖地上的方块，掉落仍在外层。
pub(super) fn payload(
    st: &AuthorityState,
    player: mw_session::PlayerId,
    cmd: &super::AuthorityCommand,
    stage: &DropsStage,
) -> Result<Vec<u8>> {
    let aboard_loc = st
        .aboard(player)
        .filter(|_| matches!(cmd, super::AuthorityCommand::Throw { .. }))
        .map(|a| mw_mod_drops::DropLocation::in_space(st.cur_dim.as_str(), a.space));
    payload_in(st, aboard_loc.as_ref(), None, stage)
}

/// 同 [`payload`]，但可显式指定目标空间；给了 `at` 就全部落在那一点。
pub(super) fn payload_in(
    st: &AuthorityState,
    loc: Option<&mw_mod_drops::DropLocation>,
    at: Option<[f64; 3]>,
    stage: &DropsStage,
) -> Result<Vec<u8>> {
    use mw_runtime::action::Stage;
    let spawns = stage.spawns();
    if spawns.is_empty() {
        return Ok(Stage::encode(stage));
    }
    if stage.remaining().next().is_some() {
        bail!("unsupported drops stage");
    }
    let mm = |v: [f64; 3]| v.map(|c| (c * 1000.0).round() as i64);
    let mut lines = Vec::with_capacity(spawns.len());
    for spawn in spawns {
        if spawn.scatter {
            bail!("unsupported drops stage");
        }
        let item = table_index(st, &spawn.key).ok_or_else(|| anyhow!("item not in world table"))?;
        let (pos, vel) = (mm(at.unwrap_or(spawn.pos)), mm(spawn.vel.map(f64::from)));
        let cur_dim = st.cur_dim.as_str();
        let line = match loc {
            Some(l) => match l.space {
                Some(space) => format!(
                    "spawn_in {} {} {} {} {} {} {item} {} {} {} 1 {space} {}",
                    pos[0],
                    pos[1],
                    pos[2],
                    vel[0],
                    vel[1],
                    vel[2],
                    spawn.count,
                    spawn.delay_ms,
                    l.dim,
                    l.frame
                ),
                None => format!(
                    "spawn_in {} {} {} {} {} {} {item} {} {} {} 0 {}",
                    pos[0],
                    pos[1],
                    pos[2],
                    vel[0],
                    vel[1],
                    vel[2],
                    spawn.count,
                    spawn.delay_ms,
                    l.dim,
                    l.frame
                ),
            },
            None if cur_dim != mw_mod_drops::DEFAULT_DIM => format!(
                "spawn_in {} {} {} {} {} {} {item} {} {} {cur_dim} 0 {}",
                pos[0],
                pos[1],
                pos[2],
                vel[0],
                vel[1],
                vel[2],
                spawn.count,
                spawn.delay_ms,
                mw_mod_drops::DEFAULT_FRAME
            ),
            None => format!(
                "spawn {} {} {} {} {} {} {item} {} {}",
                pos[0], pos[1], pos[2], vel[0], vel[1], vel[2], spawn.count, spawn.delay_ms
            ),
        };
        lines.push(line);
    }
    Ok(lines.join("\n").into_bytes())
}
