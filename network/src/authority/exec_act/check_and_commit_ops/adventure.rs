//! 冒险模式在扩展右键钩子（水桶、扳手、搬迁器、谐导棒、封门、农耕、畜牧）前的白名单校验。

use super::*;
use crate::authority::{exec_act_commit, factory, fishing, husbandry};
use mw_mod_player::Mode;
use mw_mod_terrain::TerrainStage;
use mw_packs::server::PendingTx;
use mw_world::AIR;

/// 校验扩展右键钩子产出的地形变更是否符合冒险模式的 `CanDestroy` / `CanPlaceOn` 白名单。
///
/// 无实际变化的原地重写（例如闲置饲槽写回同一方块 ID）视为非地形修改并放行；
/// 改为 `AIR` 要求手持物品的 `can_destroy` 包含目标原方块，
/// 改为非 `AIR` 要求手持物品的 `can_place_on` 包含被点击方块。
pub(in crate::authority) fn check_use_terrain(
    st: &AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    (pos, hand): ([Coord; 3], u8),
    stage: &TerrainStage,
) -> Result<()> {
    let Some(core) = views.player.core(player.0) else {
        return Ok(());
    };
    if core.mode != Mode::Adventure {
        return Ok(());
    }
    let reg = views.player.registry();
    let held = match hand {
        0 => core.active().held(),
        _ => core.active().off_held(),
    };
    let clicked_name = views
        .terrain
        .block(pos)
        .and_then(|id| st.catalog.block_names.get(id.0 as usize))
        .map(String::as_str);
    for (cell, new_id) in stage.iter() {
        let old_id = views.terrain.block(cell);
        if old_id == Some(new_id) {
            continue;
        }
        let allowed = if new_id == AIR {
            let old_name = old_id
                .and_then(|id| st.catalog.block_names.get(id.0 as usize))
                .map(String::as_str);
            old_name.is_some_and(|name| held.is_some_and(|s| reg.can_destroy(s, name)))
        } else {
            clicked_name.is_some_and(|name| held.is_some_and(|s| reg.can_place_on(s, name)))
        };
        if !allowed {
            bail!(Refusal::of(RefuseRule::NoAccess));
        }
    }
    Ok(())
}

/// 分发主手右键扩展钩子（滤网、水桶/工具/钓鱼、农耕、畜牧），并在提交前统一校验冒险模式白名单。
pub(super) fn run_use_hooks(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    (pos, face, look): ([Coord; 3], u8, u8),
    use_tx: &mut Option<PendingTx>,
) -> Result<Option<CommandReceipt>> {
    let player = who.0;
    let expect_rev = match *cmd {
        AuthorityCommand::Use {
            expect_chunk_rev, ..
        } => expect_chunk_rev,
        _ => 0,
    };
    if let Some(key) = factory::card::check(views, player, pos, expect_rev)? {
        let receipt = st.apply_card(who, pos, key)?;
        if let Some(tx) = use_tx.take() {
            tx.commit();
        }
        return Ok(Some(receipt));
    }
    if let Some(done) = fishing::hook(st, views, player, (pos, face, look), expect_rev)? {
        // 有些右键会改到点中区块之外（区域封存盘），写到的区块都要有编辑权，冒险模式也须过白名单。
        let written = match &done {
            fishing::Used::Commit(p) | fishing::Used::CommitThen(p, _) => {
                Some(&p.outcome.stages.terrain)
            }
            fishing::Used::Move(m) => Some(&m.0.outcome.stages.terrain),
            fishing::Used::Quiet(_) => None,
        };
        if let Some(terrain) = written {
            check_use_terrain(st, views, player, (pos, 0), terrain)?;
            exec_act_commit::may_write(st, ticket, terrain)?;
        }
        let receipt = done.finish(st, who, cmd)?;
        if let Some(tx) = use_tx.take() {
            tx.commit();
        }
        return Ok(Some(receipt));
    }
    let now_ms = st.world.now_ms();
    if let Some(p) = crate::authority::hand_use::base_farming::plan_use_any(
        st, views, player, pos, expect_rev, now_ms,
    )? {
        check_use_terrain(st, views, player, (pos, 0), &p.outcome.stages.terrain)?;
        let receipt = exec_act_commit::commit(st, who, cmd, p)?;
        if let Some(tx) = use_tx.take() {
            tx.commit();
        }
        return Ok(Some(receipt));
    }
    if let Some(p) = husbandry::plan::plan_use(st, views, player, pos, expect_rev, now_ms)? {
        check_use_terrain(st, views, player, (pos, 0), &p.outcome.stages.terrain)?;
        let receipt = exec_act_commit::commit(st, who, cmd, p)?;
        if let Some(tx) = use_tx.take() {
            tx.commit();
        }
        return Ok(Some(receipt));
    }
    Ok(None)
}
