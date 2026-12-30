//! 纯底座农耕右键计划与提交钩子：兼容单机与独立服务端，提交成功后才落实堆肥桶状态变更。

use super::apply_use::apply_action;
use super::classify;
use crate::authority::exec_act::Planned;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim_within, Sight};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerStage};
use mw_mod_voxel_sim::Pos;
use mw_runtime::action::{Domain, Ledger};
use mw_session::PlayerId;
use mw_world::{BlockId, ChunkPos, CHUNK_SIZE};

/// 命令成功后要同步到 `PhysicsState::composters` 的待决变更。
#[derive(Clone, Debug)]
pub(in crate::authority) enum PendingCompost {
    Add { pos: Pos, item: String, salt: u64 },
    Harvest { pos: Pos },
}

/// 命令开始前清掉上次遗留的待决堆肥操作。
pub(in crate::authority) fn begin(st: &mut AuthorityState) {
    st.dim.wildlife.clear_pending_compost();
}

/// 命令提交成功后应用堆肥桶层数变更。
pub(in crate::authority) fn settle(st: &mut AuthorityState) {
    st.dim.wildlife.commit_pending_compost();
}

/// 先询问 `farm` 可选包（启用时），未接管再由纯底座农耕处理。
pub(in crate::authority) fn plan_use_any(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
    expect_rev: u64,
    now: u64,
) -> Result<Option<Planned>> {
    if let Some(p) =
        crate::authority::farm::plan::plan_use(st, views, player, pos, expect_rev, now)?
    {
        return Ok(Some(p));
    }
    plan_use(st, views, player, pos, expect_rev, now)
}

pub(super) fn id_of(names: &[String], name: &str) -> Result<BlockId> {
    let idx = names
        .iter()
        .position(|n| n == name)
        .with_context(|| format!("missing block {name}"))?;
    Ok(BlockId(idx as u32))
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
        let checked = PlayerDomain::check(views.player, &intent)
            .map_err(|r| anyhow!("player rejected: {r:?}"))?;
        PlayerDomain::apply(views.player, &mut stage, &checked.plan)
            .map_err(|r| anyhow!("player apply failed: {r:?}"))?;
    }
    Ok(stage)
}

fn planned(stages: BaseStages, chunk: ChunkPos) -> Planned {
    Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk,
    }
}

/// 规划纯底座农耕、骨粉与堆肥桶右键操作。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
    expect_rev: u64,
    now: u64,
) -> Result<Option<Planned>> {
    let Some(block_name) = views
        .terrain
        .block(pos)
        .and_then(|b| st.catalog.block_names.get(b.0 as usize).cloned())
    else {
        return Ok(None);
    };
    let core = views.player.core(player.0).context("player missing")?;
    let held_key = core
        .active()
        .held()
        .map(|s| views.player.registry().get(s.item).key.clone());
    let composter_level = st.dim.wildlife.composter_level(pos);
    let farm_active = st.dim.farm.is_some();
    let Some(action) = classify(
        &block_name,
        held_key.as_deref(),
        composter_level,
        farm_active,
    ) else {
        return Ok(None);
    };

    let eye = views.eye(player.0).context("player missing")?;
    let boxes = |p: [Coord; 3]| {
        let blocks = if p == pos {
            views.terrain.selectable(p)
        } else {
            views.terrain.solid(p)
        };
        if blocks {
            vec![mw_world::state::Aabb::FULL]
        } else {
            Vec::new()
        }
    };
    check_aim_within(views.reach(player.0), eye, pos, Sight::Block, &boxes)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;

    let chunk = ChunkPos::new(
        pos[0].div_euclid(coord(CHUNK_SIZE)),
        pos[1].div_euclid(coord(CHUNK_SIZE)),
        pos[2].div_euclid(coord(CHUNK_SIZE)),
    );
    if expect_rev != 0 && views.terrain.chunk_rev([chunk.x, chunk.y, chunk.z]) != Some(expect_rev) {
        bail!("stale chunk revision");
    }

    let creative = core.mode == Mode::Creative;
    let Some(stages) = apply_action(st, views, player, creative, pos, now, action)? else {
        return Ok(None);
    };
    Ok(Some(planned(stages, chunk)))
}
