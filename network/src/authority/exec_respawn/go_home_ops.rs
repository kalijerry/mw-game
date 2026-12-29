//! 从 `exec_respawn` 拆出：`go_home`、`bed_stands`、`commit`。

use super::*;

/// 重生后该在哪个维度：绑定的床还在就是床所在的维度，没绑床或床没了就是主维度。
/// 不在当前维度时换过去，并把落点记成床顶或主维度出生点。
pub(super) fn go_home(st: &mut AuthorityState, ticket: &[u8; 32], player: PlayerId) -> Result<()> {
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
            st.online.chat.tell(player, gone.into())?;
        }
    }
    let (home, feet) = match home {
        Some(found) => found,
        None if here.is_main() => return Ok(()),
        None => {
            let main = DimensionId::main();
            let feet = st.in_dim(&main, |st| {
                super::super::spawn::main_spawn(st, ticket, player)
            })??;
            (main, feet)
        }
    };
    let now = st.server.started.elapsed().as_millis() as u64;
    let who = (player, OpId(0), now, Digest(0));
    // 分两条记：先换维（记下离开处），再把目的维度的落点记成床顶。
    let leave = st.player_feet(player);
    st.log_dimension(who, home.as_str(), leave, &[])?;
    st.route
        .dims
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
pub(in super::super) fn bed_stands(st: &AuthorityState, bed: [Coord; 3]) -> bool {
    let Ok(snapshot) = st.terrain_snapshot() else {
        return false;
    };
    let terrain = LocalTerrain::gather(snapshot, &st.catalog.block_table, &st.chunk_revs, bed, bed);
    let block = terrain.block(bed);
    block.is_some()
        && (mw_sandbox::bed::names().any(|n| terrain.block_id(&n) == block)
            || mw_sandbox::opening::rest_spots().any(|name| terrain.block_id(name) == block))
}

/// 判定床、篝火或一次性草席床是否仍在原地（用于睡眠维持检测，不影响重生点校验）。
pub(in super::super) fn bed_or_straw_stands(st: &AuthorityState, bed: [Coord; 3]) -> bool {
    if bed_stands(st, bed) {
        return true;
    }
    let Ok(snapshot) = st.terrain_snapshot() else {
        return false;
    };
    let terrain = LocalTerrain::gather(snapshot, &st.catalog.block_table, &st.chunk_revs, bed, bed);
    let block = terrain.block(bed);
    block.is_some() && terrain.block_id(mw_sandbox::bed::STRAW_BED) == block
}

pub(super) fn commit(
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
        hardcore_spectator,
    } = planned;
    let placements = st.terrain_snapshot().map_or(0, |t| t.placements);
    let expected = CommandReceipt {
        chunk: ChunkPos::new(0, 0, 0),
        revision: st.life.vitals.stable_rev(player.0) + 1,
        placements,
    };
    let mut parts = Vec::new();
    parts.extend(st.player_part(player, &stage));
    parts.push(st.life.vitals.part(player.0, &vitals, None));
    parts.extend(st.life.diets.part(player.0, &diet));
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
    if hardcore_spectator {
        st.presence.3.entry(player).or_default().fly = true;
    }
    st.life.vitals.commit(player.0, vitals, None, at);
    st.life.vitals.clear_hurts(player.0);
    st.life.diets.commit(diet, at);
    // 计划阶段已核对在线位姿与落点，同一线程上不会失败。
    st.place_player(player, feet);
    if let Some(combat) = st.dim.combat.as_mut() {
        combat.player_revived(at, player, feet, &mut st.dim.wildlife);
    }
    Ok(expected)
}
