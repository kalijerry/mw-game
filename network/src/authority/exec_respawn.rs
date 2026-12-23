//! 重生：死亡中的发令玩家满体征、补满饱腹，回到绑定且仍在的床边，否则回到出生点。规则与单机一致。
//!
//! 流程：体征域 `Respawn` 只在死亡后成立（活着时整条拒绝），饮食域补满饱腹，玩家域写入新位姿。
//! 落点：个人重生点带床且该处仍是床、脚下可站时回到床顶；床远在视距外也先载入、挪过视距中心再核对。
//! 床没了或落点被挡就回出生点（`find_spawn` 的安全地面）。重生点只记坐标与床位，不记维度：当前维度
//! 那一格不是床时，提交后到别的维度里找（见 [`bed_home`]），找到就换过去。
//! 位置以服务端发布的位姿为准：提交后把在线位姿挪到落点（其他玩家下一次可见集合里就是新位置），
//! 客户端随后按入场请求取回这个位置。没有有效的在线位姿时整条拒绝，什么都不改。
//!
//! 与其他生命命令一致：先落交接日志再提交，被拒时把“未执行”封存在原操作号下，同号重放返回原回执，
//! 不会再次重生。回执 `revision` 是体征域的稳定修订，目标区块恒为原点区块，累计放置数不变。

use super::act_terrain::LocalTerrain;
use super::command::{AuthorityCommand, CommandReceipt};
use super::exec_life::settle;
use super::handoff::Ledger;
use super::presence::clear;
use super::spawn::find_spawn;
use super::state::AuthorityState;
use anyhow::{anyhow, ensure, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mod_diet::{DietDomain, DietStage, Intent as DietIntent, Op as DietOp};
use mw_mod_player::{Op as PlayerOp, PlayerStage, Pose, Respawn};
use mw_mod_terrain::TerrainRead;
use mw_mod_vitals::{Intent, Op, VitalsDomain, VitalsStage};
use mw_runtime::action::Domain;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::ChunkPos;
use mw_worldgen::dimension::DimensionId;

/// 核对通过、等待提交的重生。
struct Planned {
    vitals: VitalsStage,
    diet: DietStage,
    player: PlayerStage,
    feet: [f64; 3],
}

/// 已通过票据与会话准入的重生命令。拒绝时状态未变，结论封存为未执行。
pub(super) fn run_respawn(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let done = plan(st, ticket, player, now).and_then(|p| commit(st, (player, op, now, digest), p));
    settle(st, who, now, done)
}

fn plan(st: &mut AuthorityState, ticket: &[u8; 32], player: PlayerId, now: u64) -> Result<Planned> {
    st.ensure_player(player, ticket, now)?;
    ensure!(
        st.vitals.rec(player.0).is_some_and(|r| r.is_dead()),
        "player is not dead"
    );
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::Respawn,
    };
    let checked = VitalsDomain::check(&st.vitals.state, &intent)
        .map_err(|r| anyhow!("respawn rejected: {r:?}"))?;
    let mut vitals = VitalsStage::default();
    VitalsDomain::apply(&st.vitals.state, &mut vitals, &checked.plan)
        .map_err(|r| anyhow!("respawn rejected: {r:?}"))?;
    let creative = st
        .players
        .state
        .core(player.0)
        .is_none_or(|c| c.mode == mw_mod_player::Mode::Creative);
    let refill = DietIntent {
        player: player.0,
        expect_rev: None,
        op: DietOp::Refill,
    };
    let view = st.diets.view(player.0, creative);
    let refill =
        DietDomain::check(&view, &refill).map_err(|r| anyhow!("refill rejected: {r:?}"))?;
    let mut diet = DietStage::default();
    DietDomain::apply(&view, &mut diet, &refill.plan)
        .map_err(|r| anyhow!("refill rejected: {r:?}"))?;
    // 落点必须能写进在线位姿：没有有效位姿的玩家无法告诉别人和自己新位置。
    ensure!(
        st.joined_feet(player).is_some(),
        "respawn point unavailable"
    );
    let feet = respawn_feet(st, ticket, player)?;
    let core = st
        .players
        .state
        .core(player.0)
        .ok_or_else(|| anyhow!("player not present"))?;
    let pose = Pose {
        pos: feet,
        ..core.pose
    };
    let player_stage = st.players.plan(player, PlayerOp::SetPose(pose), None)?;
    Ok(Planned {
        vitals,
        diet,
        player: player_stage,
        feet,
    })
}

/// 落点脚底位置：绑定的床还在就是床顶，否则出生点。
fn respawn_feet(st: &mut AuthorityState, ticket: &[u8; 32], player: PlayerId) -> Result<[f64; 3]> {
    if let Some((bed, feet)) = bound_bed(st, player) {
        // 床可能远在视距外：先载入，把视距中心挪过去核对，再挪回来，提交时才真正过去。
        let before = st.joined_feet(player);
        load(st, bed);
        st.grants.approach(player, feet);
        let ok = bed_stands(st, bed) && clear(st, ticket, feet, feet);
        if let Some(back) = before {
            st.grants.approach(player, back);
        }
        if ok {
            return Ok(feet);
        }
    }
    let spawn = find_spawn(st, ticket)
        .map(super::spawn::standing)
        .and_then(|feet| {
            ensure!(clear(st, ticket, feet, feet), "respawn point unavailable");
            Ok(feet)
        });
    match st.joined_feet(player) {
        // 额外维度里没地方落脚也要能重生：先原地起来，接着换回主维度。
        Some(here) if !st.cur_dim.is_main() => Ok(spawn.unwrap_or(here)),
        _ => spawn,
    }
}

/// 绑定的床位和床顶落点。
fn bound_bed(st: &AuthorityState, player: PlayerId) -> Option<([Coord; 3], [f64; 3])> {
    match st.players.state.core(player.0)?.respawn? {
        Respawn {
            pos,
            bed: Some(bed),
        } => Some((bed, pos)),
        _ => None,
    }
}

/// 把床和头顶所在的区块载入；载不出时后面的核对自然不过。
fn load(st: &mut AuthorityState, bed: [Coord; 3]) {
    for dy in [0, 2] {
        let cell = mw_world::BlockPos::new(bed[0], bed[1].saturating_add(dy), bed[2]);
        let _ = st.ensure_resident(cell.chunk());
    }
}

/// 执行一条命令；重生成功而床在别的维度时，接着把人换过去。
/// 只在本次执行前还死着时换，同号重放不会把已经走开的人拉回去。
pub(super) fn then_home<R>(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    cmd: &AuthorityCommand,
    run: impl FnOnce(&mut AuthorityState) -> Result<R>,
) -> Result<R> {
    let dead = matches!(cmd, AuthorityCommand::Respawn)
        .then(|| st.grants.resolve_ticket(ticket))
        .flatten()
        .map(|(player, _)| player)
        .filter(|p| st.vitals.rec(p.0).is_some_and(|r| r.is_dead()));
    let out = run(st)?;
    if let Some(player) = dead {
        // 换不过去时人已经在本维度的出生点复活，不算命令失败。
        if let Err(e) = go_home(st, ticket, player) {
            eprintln!("mw-network: 重生后换回原来的维度失败：{e:#}");
        }
    }
    Ok(out)
}

/// 重生后该在哪个维度：绑定的床还在就是床所在的维度，没绑床或床没了就是主维度。
/// 不在当前维度时换过去，并把落点记成床顶或主维度出生点。
fn go_home(st: &mut AuthorityState, ticket: &[u8; 32], player: PlayerId) -> Result<()> {
    let stored = st.players.dimension(player).to_owned();
    let here = DimensionId::parse(&stored).unwrap_or_else(|_| DimensionId::main());
    let mut home = None;
    if let Some((bed, feet)) = bound_bed(st, player) {
        let mut dims = st.extra_dims();
        dims.insert(0, DimensionId::main());
        dims.retain(|d| *d != here);
        let found = |st: &mut AuthorityState| {
            load(st, bed);
            bed_stands(st, bed)
        };
        if st.in_dim(&here, found)? {
            return Ok(());
        }
        for dim in dims {
            if st.in_dim(&dim, found)? {
                home = Some((dim, feet));
                break;
            }
        }
        if home.is_none() {
            let gone = "绑定的床铺已损坏或移除，已回到世界出生点";
            st.chat.tell(player, gone.into())?;
        }
    }
    let (home, feet) = match home {
        Some(found) => found,
        None if here.is_main() => return Ok(()),
        None => {
            let main = DimensionId::main();
            let feet = st.in_dim(&main, |st| super::spawn::main_spawn(st, ticket, player))??;
            (main, feet)
        }
    };
    let now = st.started.elapsed().as_millis() as u64;
    let who = (player, OpId(0), now, Digest(0));
    // 分两条记：先换维（记下离开处），再把目的维度的落点记成床顶。
    let leave = st.player_feet(player);
    st.log_dimension(who, home.as_str(), leave, &[])?;
    st.dims
        .switch(player, home.clone())
        .map_err(|e| anyhow!("dimension switch failed: {e}"))?;
    st.players.change_dimension(player, home.as_str(), leave);
    st.log_dimension(who, home.as_str(), Some(feet), &[])?;
    st.players
        .change_dimension(player, home.as_str(), Some(feet));
    st.ensure_factory_in(&home)?;
    st.leave(player);
    // 以前离开目的维度时记下的位姿作废，不然会从那里入场。
    st.decks.saved_players.remove(&player);
    st.grants.track_position(player, feet);
    st.in_dim(&home, |st| {
        st.reconcile_residency();
    })
}

/// `bed` 处现在是床：区块已载入且方块名是床。读不到一律当作没有。
pub(super) fn bed_stands(st: &AuthorityState, bed: [Coord; 3]) -> bool {
    let Ok(snapshot) = st.terrain_snapshot() else {
        return false;
    };
    let terrain = LocalTerrain::gather(snapshot, &st.block_table, &st.chunk_revs, bed, bed);
    let block = terrain.block(bed);
    block.is_some()
        && (mw_sandbox::bed::names().any(|n| terrain.block_id(&n) == block)
            || mw_sandbox::opening::rest_spots().any(|name| terrain.block_id(name) == block))
}

fn commit(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    planned: Planned,
) -> Result<CommandReceipt> {
    let (player, _, _, _) = who;
    let Planned {
        vitals,
        diet,
        player: stage,
        feet,
    } = planned;
    let placements = st.terrain_snapshot().map_or(0, |t| t.placements);
    let expected = CommandReceipt {
        chunk: ChunkPos::new(0, 0, 0),
        revision: st.vitals.stable_rev(player.0) + 1,
        placements,
    };
    let mut parts = Vec::new();
    parts.extend(st.player_part(player, &stage));
    parts.push(st.vitals.part(player.0, &vitals, None));
    parts.extend(st.diets.part(player.0, &diet));
    st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &expected.encode(),
    )?;
    // 日志已落：玩家、体征与饮食的提交对已核对的修订不可失败。
    let at = st.world.now_ms();
    st.players.commit_stage(stage, at);
    st.vitals.commit(player.0, vitals, None, at);
    st.vitals.clear_hurts(player.0);
    st.diets.commit(diet, at);
    // 计划阶段已核对在线位姿与落点，同一线程上不会失败。
    st.place_player(player, feet);
    if let Some(combat) = st.combat.as_mut() {
        combat.player_revived(at, player, feet, &mut st.wildlife);
    }
    Ok(expected)
}
