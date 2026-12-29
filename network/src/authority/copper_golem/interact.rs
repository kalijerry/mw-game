//! 铜块上放置雕瓜召唤铜傀儡、铜箱/雕像涂蜡与斧头刮除、雕像换姿势及铜傀儡实体交互。

use crate::authority::exec_act::Planned;
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use crate::authority::CommandReceipt;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_items::ToolKind;
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_sandbox::copper_golem::{
    copper_chest_name, copper_chest_state, copper_statue_name, copper_statue_state, is_wax_item,
    CARVED_PUMPKIN_BLOCK, COPPER_BLOCK,
};
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 放置方块后检查是否构成“铜块上放雕瓜”，若成立则原子消去两格并召唤铜傀儡。
pub(in crate::authority) fn try_summon_on_place(
    st: &mut AuthorityState,
    pos: [Coord; 3],
    block_name: &str,
) -> Result<Option<u64>> {
    if block_name != CARVED_PUMPKIN_BLOCK {
        return Ok(None);
    }
    let below = [pos[0], pos[1] - 1, pos[2]];
    let is_copper_base = st
        .block_names_near()
        .ok()
        .is_some_and(|names| names(below) == Some(COPPER_BLOCK));
    if !is_copper_base {
        return Ok(None);
    }
    let air = st
        .catalog
        .block_table
        .id("base:air")
        .unwrap_or(mw_world::AIR);
    if !st.land_bulk(&group(&[(pos, air), (below, air)]))? {
        return Ok(None);
    }
    let now = st.world.now_ms();
    let id = st.copper_golems.spawn_at(below, 0, now);
    Ok(Some(id))
}

/// 玩家手持物品或空手右键铜箱（涂蜡/刮蜡/刮氧化）或铜傀儡雕像（换姿势/涂蜡/刮蜡/刮除氧化唤醒）。
pub(in crate::authority) fn plan_block_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let block_name = views
        .terrain
        .block(pos)
        .and_then(|b| st.catalog.block_names.get(b.0 as usize))
        .map(String::as_str);
    let Some(name) = block_name else {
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
    let quiet = |st: &AuthorityState| -> Result<Used> {
        let rev = st
            .world
            .revision(crate::authority::terrain::TERRAIN_ID)
            .unwrap_or(0);
        let placements = st
            .world
            .snapshot_of::<crate::authority::terrain::TerrainSnapshot>(
                crate::authority::terrain::TERRAIN_ID,
            )
            .map_or(0, |(_, s)| s.placements);
        Ok(Used::Quiet(CommandReceipt {
            chunk,
            revision: rev,
            placements,
        }))
    };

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
        let staged = maybe_spend_wax(
            views,
            player,
            active.selected,
            held_key,
            spend_wax && !creative,
            chunk,
        )
        .transpose()?;
        st.copper_golems.chest_ox.remove(&pos);
        st.land_bulk(&group(&[(pos, next_id)]))?;
        return staged.map_or_else(|| quiet(st), Ok).map(Some);
    }

    let (stage, waxed) = statue_state.unwrap();
    if held.is_none() {
        st.copper_golems.cycle_statue_pose(pos);
        return quiet(st).map(Some);
    }
    if held_is_wax && !waxed {
        let next_name = copper_statue_name(stage, true);
        if let Some(next_id) = st.catalog.block_table.id(next_name) {
            let staged =
                maybe_spend_wax(views, player, active.selected, held_key, !creative, chunk)
                    .transpose()?;
            st.land_bulk(&group(&[(pos, next_id)]))?;
            return staged.map_or_else(|| quiet(st), Ok).map(Some);
        }
        return Ok(None);
    }
    if held_is_axe {
        if waxed {
            let next_name = copper_statue_name(stage, false);
            if let Some(next_id) = st.catalog.block_table.id(next_name) {
                st.land_bulk(&group(&[(pos, next_id)]))?;
                return quiet(st).map(Some);
            }
        } else if stage == 3 {
            // 斧头刮除彻底氧化的雕像：原地重新唤醒为第 2 档（锈蚀）铜傀儡。
            let air = st
                .catalog
                .block_table
                .id("base:air")
                .unwrap_or(mw_world::AIR);
            if st.land_bulk(&group(&[(pos, air)]))? {
                st.copper_golems.statues.remove(&pos);
                let now = st.world.now_ms();
                st.copper_golems.spawn_at(pos, 2, now);
                return quiet(st).map(Some);
            }
        } else if stage > 0 {
            let next_name = copper_statue_name(stage - 1, false);
            if let Some(next_id) = st.catalog.block_table.id(next_name) {
                st.land_bulk(&group(&[(pos, next_id)]))?;
                return quiet(st).map(Some);
            }
        }
    }
    Ok(None)
}

fn maybe_spend_wax(
    views: &BaseViews<'_>,
    player: PlayerId,
    selected: usize,
    held_key: Option<&str>,
    spend: bool,
    chunk: ChunkPos,
) -> Option<Result<Used>> {
    if !spend {
        return None;
    }
    let key = held_key?.to_owned();
    let res = (|| -> Result<Used> {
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
        PlayerDomain::apply(views.player, &mut stage, &checked.plan)
            .map_err(|r| anyhow!("{r:?}"))?;
        let stages = BaseStages {
            player: stage,
            ..Default::default()
        };
        Ok(Used::Commit(Box::new(Planned {
            outcome: Outcome {
                stages,
                ledger: Ledger::default(),
                pins: Vec::new(),
                touched: Vec::new(),
                output: Vec::new(),
                handoff: None,
            },
            chunk,
        })))
    })();
    Some(res)
}

/// 玩家与活跃铜傀儡交互：空手吐出携带物；蜂蜡涂蜡；斧头去蜡或刮除氧化。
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
    if held_key.is_none() {
        let Some(held) = rec.held.clone() else {
            return Ok(false);
        };
        st.spawn_golem_drop(rec.pos_mm, &held, now)?;
        if let Some(live) = st.copper_golems.golems.get_mut(&golem_id) {
            live.held = None;
            live.visited.clear();
        }
        let _ = player;
        return Ok(true);
    }
    if held_key.is_some_and(is_wax_item) && !rec.waxed {
        if let Some(live) = st.copper_golems.golems.get_mut(&golem_id) {
            live.waxed = true;
            live.ox_timer_ms = 0;
        }
        return Ok(true);
    }
    if held_is_axe {
        if let Some(live) = st.copper_golems.golems.get_mut(&golem_id) {
            if live.waxed {
                live.waxed = false;
                live.ox_timer_ms = 0;
                return Ok(true);
            }
            if live.oxidation > 0 {
                live.oxidation -= 1;
                live.ox_timer_ms = 0;
                return Ok(true);
            }
        }
    }
    Ok(false)
}
