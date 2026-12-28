//! 经现有 `Use` 与 `Break` 命令的农耕钩子：开垦、种植、收获、拆除同步。钩子在核对阶段只改宿主的草稿，提交成功后才由 [`settle`] 换入，失败则丢弃。

use super::grid::ServerGrid;
use super::plant_plan;
use crate::authority::command::AuthorityCommand;
use crate::authority::exec_act::Planned;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim_within, Sight};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_mod_farm::host::{
    crop_stage_of, seed_traits, use_kind, Env, UseKind, CROP_STICK, CROP_STICK_BLOCK, TRAITS_KEY,
};
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_session::PlayerId;
use mw_world::{BlockId, BlockPos, ChunkPos, AIR, CHUNK_SIZE};
mod plan_use_ops;
pub(in crate::authority) use plan_use_ops::plan_use;
pub(in crate::authority) use plan_use_ops::settle;
mod adopt;
pub(in crate::authority) use adopt::adopt_saplings;

/// 命令开始前清掉上一次遗留的草稿。
pub(in crate::authority) fn begin(st: &mut AuthorityState) {
    if let Some(farm) = st.farm.as_mut() {
        farm.pending = None;
    }
}

/// 拆除命令的目标：提交后目标格已是空气，所以提交前先记下是什么。
pub(in crate::authority) struct Broken {
    pos: [Coord; 3],
    name: String,
}

/// 拆除命令指向农耕方块时记下目标。
pub(in crate::authority) fn peek_break(
    st: &AuthorityState,
    cmd: &AuthorityCommand,
) -> Option<Broken> {
    st.farm.as_ref()?;
    let AuthorityCommand::Break { pos, .. } = *cmd else {
        return None;
    };
    let name = block_name(st, pos)?;
    plant_plan::is_tracked_break(&name).then_some(Broken { pos, name })
}

fn block_name(st: &AuthorityState, pos: [Coord; 3]) -> Option<String> {
    let (_, snap) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
    block_name_in(snap, &st.catalog.block_names, pos)
}

/// 存档方块表里某个名字的编号。
pub(super) fn block_id(names: &[String], name: &str) -> Result<u32> {
    let found = names.iter().position(|n| n == name);
    Ok(found.with_context(|| format!("存档方块表缺少 {name}"))? as u32)
}

/// 地形快照里某格的方块名；区块未装入返回 `None`。
pub(super) fn block_name_in(
    snap: &TerrainSnapshot,
    names: &[String],
    pos: [Coord; 3],
) -> Option<String> {
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let chunk = snap.chunks.get(&ChunkPos::new(x, y, z))?;
    let local = BlockPos::new(pos[0], pos[1], pos[2]).local();
    names.get(chunk.get(local).0 as usize).cloned()
}

pub(super) fn bp(pos: [Coord; 3]) -> BlockPos {
    BlockPos::new(pos[0], pos[1], pos[2])
}

pub(super) fn player_stage(
    views: &BaseViews<'_>,
    player: PlayerId,
    ops: Vec<Op>,
) -> Result<PlayerStage> {
    let mut stage = PlayerStage::default();
    for op in ops {
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op,
        };
        let checked = PlayerDomain::check(views.player, &intent).map_err(|r| anyhow!("{r:?}"))?;
        PlayerDomain::apply(views.player, &mut stage, &checked.plan)
            .map_err(|r| anyhow!("{r:?}"))?;
    }
    Ok(stage)
}
