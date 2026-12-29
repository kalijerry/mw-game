//! 铜块上放置雕瓜召唤铜傀儡、铜箱/雕像纯规划右键交互与铜傀儡实体原子交互。

use super::journal::{build_drop_payload, commit_world_and_golem, next_host, terrain_payload};
use crate::authority::exec_act::Planned;
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TERRAIN_ID;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_items::ToolKind;
use mw_mod_drops::DROPS_ID;
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_mod_terrain::TerrainStage;
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_sandbox::copper_golem::{
    copper_chest_name, copper_chest_state, copper_statue_name, copper_statue_state, is_wax_item,
    CARVED_PUMPKIN_BLOCK, COPPER_BLOCK,
};
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 经编辑权校验及地形/扣蜂蜡提交后才生效的铜傀儡域副作用。
pub(in crate::authority) enum CopperGolemEffect {
    ClearChestOx([Coord; 3]),
    ReviveStatue { pos: [Coord; 3], oxidation: u8 },
    CycleStatue([Coord; 3]),
}

/// 放置方块后检查是否构成“铜块上放雕瓜”，若成立则将消块与生成铜傀儡放入同一日志原子提交。
pub(in crate::authority) fn try_summon_on_place(
    st: &mut AuthorityState,
    pos: [Coord; 3],
    block_name: &str,
) -> Result<Option<u64>> {
    if block_name != CARVED_PUMPKIN_BLOCK {
        return Ok(None);
    }
    let below = [pos[0], pos[1].saturating_sub(1), pos[2]];
    let is_copper_base = st
        .block_names_near()
        .ok()
        .is_some_and(|names| names(below) == Some(COPPER_BLOCK));
    if !is_copper_base {
        return Ok(None);
    }
    let now = st.world.now_ms();
    let mut next = next_host(st)?;
    let id = next.spawn_at(below, 0, now)?;
    let payload = terrain_payload(&[(pos, "base:air"), (below, "base:air")]);
    commit_world_and_golem(st, now, vec![(TERRAIN_ID, payload)], next, &[pos, below])?;
    Ok(Some(id))
}

/// 纯规划：右键铜箱（涂蜡/刮蜡/刮氧化）或铜傀儡雕像（换姿势/涂蜡/刮蜡/刮除氧化唤醒）。
/// 不直接改写地形或 `copper_golems`，统一经 `may_write` 与同日志事务提交。
pub(in crate::authority) fn plan_block_use(
    st: &AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let Some(name) = views
        .terrain
        .block(pos)
        .and_then(|b| st.catalog.block_names.get(b.0 as usize))
        .map(String::as_str)
    else {
        return Ok(None);
    };
    let chest_state = copper_chest_state(name);
    let statue_state = copper_statue_state(name);
    if chest_state.is_none() && statue_state.is_none() {
        return Ok(None);
    }
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let held = active.held();
    let reg = views.player.registry();
    let held_key = held.map(|s| reg.get(s.item).key.as_str());
    let held_is_wax = held_key.is_some_and(is_wax_item);
    let held_is_axe = held.is_some_and(|s| {
        reg.get(s.item)
            .tool
            .is_some_and(|t| t.kind == ToolKind::Axe)
    });
    let creative = st.creative(player);
    let chunk = ChunkPos::new(
        pos[0].div_euclid(coord(CHUNK_SIZE)),
        pos[1].div_euclid(coord(CHUNK_SIZE)),
        pos[2].div_euclid(coord(CHUNK_SIZE)),
    );

    if let Some((stage, waxed)) = chest_state {
        let target = if held_is_wax && !waxed {
            Some((copper_chest_name(stage, true), true))
        } else if held_is_axe && waxed {
            Some((copper_chest_name(stage, false), false))
        } else if held_is_axe && stage > 0 {
            Some((copper_chest_name(stage - 1, false), false))
        } else {
            None
        };
        let Some((next_name, spend_wax)) = target else {
            return Ok(None);
        };
        let Some(next_id) = st.catalog.block_table.id(next_name) else {
            return Ok(None);
        };
        let player_stage = stage_wax_spend(
            views,
            player,
            active.selected,
            held_key,
            spend_wax && !creative,
        )?;
        let mut terrain = TerrainStage::default();
        terrain.set(pos, next_id);
        return Ok(Some(wrap_used(
            chunk,
            terrain,
            player_stage,
            CopperGolemEffect::ClearChestOx(pos),
        )));
    }

    let (stage, waxed) = statue_state.unwrap();
    if held.is_none() {
        return Ok(Some(wrap_used(
            chunk,
            TerrainStage::default(),
            PlayerStage::default(),
            CopperGolemEffect::CycleStatue(pos),
        )));
    }
    if held_is_wax && !waxed {
        let Some(next_id) = st.catalog.block_table.id(copper_statue_name(stage, true)) else {
            return Ok(None);
        };
        let player_stage = stage_wax_spend(views, player, active.selected, held_key, !creative)?;
        let mut terrain = TerrainStage::default();
        terrain.set(pos, next_id);
        return Ok(Some(wrap_used(
            chunk,
            terrain,
            player_stage,
            CopperGolemEffect::ClearChestOx(pos),
        )));
    }
    if held_is_axe {
        if waxed {
            if let Some(next_id) = st.catalog.block_table.id(copper_statue_name(stage, false)) {
                let mut terrain = TerrainStage::default();
                terrain.set(pos, next_id);
                return Ok(Some(wrap_used(
                    chunk,
                    terrain,
                    PlayerStage::default(),
                    CopperGolemEffect::ClearChestOx(pos),
                )));
            }
        } else if stage == 3 {
            let air = st
                .catalog
                .block_table
                .id("base:air")
                .unwrap_or(mw_world::AIR);
            let mut terrain = TerrainStage::default();
            terrain.set(pos, air);
            return Ok(Some(wrap_used(
                chunk,
                terrain,
                PlayerStage::default(),
                CopperGolemEffect::ReviveStatue { pos, oxidation: 2 },
            )));
        } else if stage > 0 {
            if let Some(next_id) = st
                .catalog
                .block_table
                .id(copper_statue_name(stage - 1, false))
            {
                let mut terrain = TerrainStage::default();
                terrain.set(pos, next_id);
                return Ok(Some(wrap_used(
                    chunk,
                    terrain,
                    PlayerStage::default(),
                    CopperGolemEffect::ClearChestOx(pos),
                )));
            }
        }
    }
    Ok(None)
}

fn wrap_used(
    chunk: ChunkPos,
    terrain: TerrainStage,
    player: PlayerStage,
    effect: CopperGolemEffect,
) -> Used {
    let stages = BaseStages {
        player,
        terrain,
        ..Default::default()
    };
    let planned = Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk,
    };
    Used::Copper(Box::new((planned, effect)))
}

fn stage_wax_spend(
    views: &BaseViews<'_>,
    player: PlayerId,
    selected: usize,
    held_key: Option<&str>,
    spend: bool,
) -> Result<PlayerStage> {
    if !spend {
        return Ok(PlayerStage::default());
    }
    let key = held_key.context("wax item missing")?.to_owned();
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::TakeSlot {
            slot: u16::try_from(selected).context("slot")?,
            key: ResKey::plain(key),
            count: 1,
        },
    };
    let checked = PlayerDomain::check(views.player, &intent).map_err(|r| anyhow!("{r:?}"))?;
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(views.player, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    Ok(stage)
}

/// 玩家与活跃铜傀儡原子交互：空手吐出携带物（掉落与清空同日志）；蜂蜡涂蜡；斧头去蜡或刮除氧化。
#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::authority) fn interact_golem(
    st: &mut AuthorityState,
    player: PlayerId,
    golem_id: u64,
    held_key: Option<&str>,
    held_is_axe: bool,
) -> Result<bool> {
    let Some(rec) = st.copper_golems.golems.get(&golem_id).cloned() else {
        return Ok(false);
    };
    let now = st.world.now_ms();
    let _ = player;
    if held_key.is_none() {
        let Some(held) = rec.held.clone() else {
            return Ok(false);
        };
        let payload = build_drop_payload(st, rec.pos_mm, &held)?;
        let mut next = next_host(st)?;
        if let Some(live) = next.golems.get_mut(&golem_id) {
            live.held = None;
            live.visited.clear();
        }
        commit_world_and_golem(st, now, vec![(DROPS_ID, payload)], next, &[])?;
        return Ok(true);
    }
    if held_key.is_some_and(is_wax_item) && !rec.waxed {
        let mut next = next_host(st)?;
        if let Some(live) = next.golems.get_mut(&golem_id) {
            live.waxed = true;
            live.ox_timer_ms = 0;
        }
        commit_world_and_golem(st, now, Vec::new(), next, &[])?;
        return Ok(true);
    }
    if held_is_axe && (rec.waxed || rec.oxidation > 0) {
        let mut next = next_host(st)?;
        if let Some(live) = next.golems.get_mut(&golem_id) {
            if live.waxed {
                live.waxed = false;
            } else {
                live.oxidation -= 1;
            }
            live.ox_timer_ms = 0;
        }
        commit_world_and_golem(st, now, Vec::new(), next, &[])?;
        return Ok(true);
    }
    Ok(false)
}
