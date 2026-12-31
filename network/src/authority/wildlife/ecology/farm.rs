//! 纯底座牧业资源产出与交互：牛挤奶、羊剪毛（16 色毛与吃草再生）、鸡定时下蛋。
//! 全程只使用整数游戏毫秒时钟与确定性哈希，无墙钟或线程依赖。

use super::super::base_ecology::mix64;
use super::rules::{
    cloth_item_for_wool, egg_lay_interval_ms, EGG_ITEM, MILK_BUCKET_ITEM, SHEEP_REGROW_MS,
};
use crate::authority::command::CommandReceipt;
use crate::authority::death_scatter::table_index;
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::writers;
use anyhow::{anyhow, ensure, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::{Domain, Reject, ResKey};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockPos;

/// 用空桶给成年 `base:meadow_cow` 挤奶：生存模式替换为 `milk_bucket`（叠放 > 1 或满包时掉落）。
pub(super) fn milk_cow(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    actor_id: u64,
    (slot, held_key, creative): (u16, String, bool),
    cell: [Coord; 3],
    receipt: &CommandReceipt,
) -> Result<&'static str> {
    let clock = st.dim.world.now_ms();
    ensure!(
        !st.dim.wildlife.ecology().is_baby(actor_id, clock),
        "cannot milk baby cow"
    );
    let (player, _, _, _) = who;
    let milk = ResKey::plain(MILK_BUCKET_ITEM.to_owned());
    let snap = st.players.snap(player, st.player_feet(player));
    let view: &(dyn PlayerRead + 'static) = &snap;
    let intent = |op| Intent {
        player: player.0,
        expect_rev: None,
        op,
    };
    if creative {
        let add = Op::Give {
            key: milk.clone(),
            count: 1,
        };
        if let Ok(checked) = PlayerDomain::check(view, &intent(add)) {
            let mut stage = PlayerStage::default();
            if PlayerDomain::apply(view, &mut stage, &checked.plan).is_ok() {
                if let Some(part) = st.player_part(player, &stage) {
                    st.log_parts(
                        Ledger::Command,
                        who,
                        Handoff::None,
                        vec![part],
                        &receipt.encode(),
                    )?;
                    st.players.commit_player(player, stage, st.world.now_ms());
                }
            }
        }
        return Ok("已挤取一桶牛奶");
    }
    let from = ResKey::plain(held_key);
    let swap = Op::SwapOne {
        slot,
        from: from.clone(),
        to: milk.clone(),
    };
    let (checked, spill) = match PlayerDomain::check(view, &intent(swap)) {
        Err(Reject::NoSpace { .. }) => (
            PlayerDomain::check(
                view,
                &intent(Op::TakeSlot {
                    slot,
                    key: from,
                    count: 1,
                }),
            ),
            true,
        ),
        other => (other, false),
    };
    let checked = checked.map_err(|r| anyhow!("{r:?}"))?;
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(view, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
    if !parts.is_empty() {
        st.log_parts(
            Ledger::Command,
            who,
            Handoff::None,
            parts,
            &receipt.encode(),
        )?;
        st.players.commit_player(player, stage, st.world.now_ms());
    }
    if spill {
        if let Some(item_id) = table_index(st, &milk) {
            st.land_spoil_as(writers::ECOLOGY, cell, (item_id, 1))?;
        }
        return Ok("已挤取牛奶桶（背包已满，已掉落在旁）");
    }
    Ok("已挤取一桶牛奶")
}

/// 用剪刀给成年未剪毛 `base:meadow_sheep` 剪毛：按毛色掉落 1..=3 块布料并损耗剪刀耐久。
pub(super) fn shear_sheep(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    actor_id: u64,
    creative: bool,
    cell: [Coord; 3],
    receipt: &CommandReceipt,
) -> Result<&'static str> {
    let clock = st.dim.world.now_ms();
    ensure!(
        !st.dim.wildlife.ecology().is_baby(actor_id, clock),
        "cannot shear baby sheep"
    );
    let (already_sheared, color) = st
        .dim
        .wildlife
        .ecology()
        .records
        .get(&actor_id)
        .map_or((true, 0), |r| (r.sheared, r.wool_color));
    ensure!(!already_sheared, "sheep already sheared");
    if !creative {
        let (player, _, _, _) = who;
        let snap = st.players.snap(player, st.player_feet(player));
        let view: &(dyn PlayerRead + 'static) = &snap;
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op: Op::WearHeld { amount: 1 },
        };
        let checked = PlayerDomain::check(view, &intent).map_err(|r| anyhow!("{r:?}"))?;
        let mut stage = PlayerStage::default();
        PlayerDomain::apply(view, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
        let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
        if !parts.is_empty() {
            st.log_parts(
                Ledger::Command,
                who,
                Handoff::None,
                parts,
                &receipt.encode(),
            )?;
            st.players.commit_player(player, stage, st.world.now_ms());
        }
    }
    let eco = st.dim.wildlife.ecology_mut();
    if let Some(rec) = eco.records.get_mut(&actor_id) {
        rec.sheared = true;
        rec.regrow_at_ms = Some(clock.saturating_add(SHEEP_REGROW_MS));
        eco.rev = eco.rev.wrapping_add(1);
    }
    let seed = st.server.world_info.0 as u64;
    let count = 1 + (mix64(seed ^ actor_id ^ clock) % 3) as u32;
    let item_key = cloth_item_for_wool(color);
    if let Some(item_id) = table_index(st, &ResKey::plain(item_key.to_owned())) {
        st.land_spoil_as(writers::ECOLOGY, cell, (item_id, count))?;
    }
    Ok("已剪取羊毛")
}

/// 击杀绵羊时按当前毛色与剪毛状态决定是否掉落羊毛。
pub(super) fn sheep_wool_drop(color: u8, sheared: bool) -> Option<&'static str> {
    if sheared {
        None
    } else {
        Some(cloth_item_for_wool(color))
    }
}

/// 每拍推进牧业动物：剪毛绵羊吃草再生羊毛、成年母鸡定时下蛋。
pub(super) fn step_farm_animals(st: &mut AuthorityState, now_ms: u64) {
    let seed = st.server.world_info.0 as u64;
    let actors = st.dim.wildlife.active_actors_all();
    let mut grazed_cells = Vec::new();
    let mut regrown_ids = Vec::new();
    let mut laid_eggs = Vec::new();

    let (grass_id, dirt_id, snap) = {
        let grass = st
            .catalog
            .block_names
            .iter()
            .position(|n| n == "base:grass")
            .map(|i| mw_world::BlockId(i as u32));
        let dirt = st
            .catalog
            .block_names
            .iter()
            .position(|n| n == "base:dirt")
            .map(|i| mw_world::BlockId(i as u32));
        let snap = st
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map(|(_, s)| s);
        (grass, dirt, snap)
    };

    for (id, kind, pos_mm) in actors {
        let cell = pos_mm.map(|v| v.div_euclid(1_000));
        if kind == "base:meadow_sheep" {
            let ready = st
                .dim
                .wildlife
                .ecology()
                .records
                .get(&id)
                .is_some_and(|r| r.sheared && r.regrow_at_ms.is_some_and(|t| now_ms >= t));
            if ready {
                if let (Some(grass), Some(dirt), Some(terrain)) = (grass_id, dirt_id, snap) {
                    let below = [cell[0], cell[1].saturating_sub(1), cell[2]];
                    let bp = BlockPos::new(below[0], below[1], below[2]);
                    if terrain
                        .chunks
                        .get(&bp.chunk())
                        .is_some_and(|c| c.get(bp.local()) == grass)
                    {
                        grazed_cells.push((below, dirt));
                        regrown_ids.push(id);
                    }
                }
            }
        } else if kind == "base:farm_fowl" {
            if st.dim.wildlife.ecology().is_baby(id, now_ms) {
                continue;
            }
            let due = st
                .dim
                .wildlife
                .ecology()
                .records
                .get(&id)
                .and_then(|r| r.next_egg_ms);
            match due {
                None => {
                    let eco = st.dim.wildlife.ecology_mut();
                    let seq = eco.egg_seq;
                    eco.egg_seq = seq.wrapping_add(1);
                    let wait = egg_lay_interval_ms(seed, id, seq);
                    if let Some(rec) = eco.records.get_mut(&id) {
                        rec.next_egg_ms = Some(now_ms.saturating_add(wait));
                        eco.rev = eco.rev.wrapping_add(1);
                    }
                }
                Some(t) if now_ms >= t => {
                    let eco = st.dim.wildlife.ecology_mut();
                    let seq = eco.egg_seq;
                    eco.egg_seq = seq.wrapping_add(1);
                    let wait = egg_lay_interval_ms(seed, id, seq);
                    if let Some(rec) = eco.records.get_mut(&id) {
                        rec.next_egg_ms = Some(now_ms.saturating_add(wait));
                        eco.rev = eco.rev.wrapping_add(1);
                    }
                    laid_eggs.push(cell);
                }
                Some(_) => {}
            }
        }
    }

    if !grazed_cells.is_empty() && st.land_bulk(&group(&grazed_cells)).unwrap_or(false) {
        let eco = st.dim.wildlife.ecology_mut();
        for id in regrown_ids {
            if let Some(rec) = eco.records.get_mut(&id) {
                rec.sheared = false;
                rec.regrow_at_ms = None;
            }
        }
        eco.rev = eco.rev.wrapping_add(1);
    }

    if !laid_eggs.is_empty() {
        if let Some(egg_id) = table_index(st, &ResKey::plain(EGG_ITEM.to_owned())) {
            for cell in laid_eggs {
                let _ = st.land_spoil_as(writers::ECOLOGY, cell, (egg_id, 1));
            }
        }
    }
}
