//! 右键世界方块交互：旗帜添加彩色地图地标、磁石绑定指南针、展示框挂图与旋转、空白地图开图。

use super::ops::{activate_blank_map, commit_host, held_map_id, receipt_for};
use crate::authority::fishing::Used;
use crate::authority::hand_use::campfire::{block_at, terrain};
use crate::authority::state::AuthorityState;
use anyhow::{Context, Result};
use mw_actions::base::BaseViews;
use mw_coord::Coord;
use mw_map::{decode_map_id, encode_pos, FrameEntry, COMPASS_DIM_KEY, COMPASS_POS_KEY, MAP_ID_KEY};
use mw_mod_player::Op;
use mw_runtime::action::ResKey;
use mw_sandbox::cartography::{
    banner_info, is_cartography_table, is_display_frame, is_lodestone, ITEM_COMPASS,
    ITEM_EMPTY_MAP, ITEM_FILLED_MAP, ITEM_GLASS_PANE, ITEM_PAPER,
};
use mw_session::PlayerId;

/// 右键世界方块时拦截制图域交互；所有方块交互均执行 `in_reach` 触及与视线校验。
pub(super) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let block_name = block_at(terrain(st)?, pos)
        .and_then(|id| st.catalog.block_names.get(id.0 as usize))
        .cloned();
    let now = st.world.now_ms();
    if let Some(name) = block_name.as_deref() {
        let is_target = banner_info(name).is_some()
            || is_cartography_table(name)
            || is_lodestone(name)
            || is_display_frame(name);
        if is_target && !in_reach_selectable(st, player, pos) {
            return Ok(None);
        }
        if let Some((color, label)) = banner_info(name) {
            return toggle_banner(st, player, pos, color, label, now);
        }
        if is_cartography_table(name) {
            let payload = cartography_ui_payload(st, player, pos);
            let _ = st.online.chat.tell(player, payload);
            return Ok(Some(Used::Quiet(receipt_for(st, pos)?)));
        }
        if is_lodestone(name) {
            return bind_lodestone(st, views, player, pos, now);
        }
        if is_display_frame(name) {
            return frame_interact(st, player, pos, name, now).map(Some);
        }
    }
    let holding_blank = views
        .player
        .core(player.0)
        .and_then(|c| c.active().held())
        .is_some_and(|s| views.player.registry().get(s.item).key == ITEM_EMPTY_MAP);
    if holding_blank {
        activate_blank_map(st, player, now)?;
        return Ok(Some(Used::Quiet(receipt_for(st, pos)?)));
    }
    Ok(None)
}

fn in_reach_selectable(st: &AuthorityState, player: PlayerId, pos: [Coord; 3]) -> bool {
    let Some(feet) = crate::authority::factory_query::feet_of(st, player) else {
        return false;
    };
    let Ok(snap) = terrain(st) else {
        return false;
    };
    mw_actions::factory::check_frequency_chest(feet, pos, &|[x, y, z]| {
        let p = mw_world::BlockPos::new(x, y, z);
        let Some(chunk) = snap.chunks.get(&p.chunk()) else {
            return Vec::new();
        };
        let id = chunk.get(p.local());
        if [x, y, z] == pos && st.catalog.block_table.is_selectable(id) {
            return vec![mw_world::state::Aabb::FULL];
        }
        let view = crate::authority::presence::TerrainView(&snap.chunks);
        st.catalog.block_table.sight_at(&view, p)
    })
    .is_ok()
}

fn toggle_banner(
    st: &mut AuthorityState,
    player: PlayerId,
    pos: [Coord; 3],
    color: [u8; 3],
    label: &str,
    now: u64,
) -> Result<Option<Used>> {
    let Some((_, _, id)) = held_map_id(st, player) else {
        return Ok(None);
    };
    let dim = st.route.dims.current(player).dim.as_str().to_owned();
    let mut sheets = st.tools.cartography.sheets.clone();
    let Some(sheet) = sheets.get_mut(id) else {
        return Ok(None);
    };
    if sheet.dim != dim {
        let _ = st
            .online
            .chat
            .tell(player, format!("地图 #{id} 属于其他维度，无法标注地标"));
        return Ok(Some(Used::Quiet(receipt_for(st, pos)?)));
    }
    if sheet.locked {
        let _ = st
            .online
            .chat
            .tell(player, format!("地图 #{id} 已锁定，无法修改旗帜地标"));
        return Ok(Some(Used::Quiet(receipt_for(st, pos)?)));
    }
    let added = sheet.toggle_banner(pos[0], pos[2], color, label.to_owned());
    let msg = if added {
        format!("已在地图 #{id} 添加{label}地标")
    } else {
        format!("已从地图 #{id} 移除{label}地标")
    };
    let stage = st.players.plan_all(player, Vec::new())?;
    let walls = st.tools.cartography.walls.clone();
    commit_host(st, player, stage, sheets, walls, now, &msg)?;
    Ok(Some(Used::Quiet(receipt_for(st, pos)?)))
}

fn bind_lodestone(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
    now: u64,
) -> Result<Option<Used>> {
    let core = views.player.core(player.0).context("player missing")?;
    let Some(held) = core.active().held() else {
        return Ok(None);
    };
    let reg = views.player.registry();
    if reg.get(held.item).key != ITEM_COMPASS {
        return Ok(None);
    }
    let slot = core.active().selected as u16;
    let dim = st.route.dims.current(player).dim.as_str().to_owned();
    let bound = ResKey::new(
        ITEM_COMPASS,
        vec![
            (COMPASS_DIM_KEY.to_owned(), dim.into_bytes()),
            (COMPASS_POS_KEY.to_owned(), encode_pos(pos)),
        ],
    );
    let from = ResKey::new(ITEM_COMPASS, item_data_vec(reg, held));
    let stage = st.players.plan_all(
        player,
        vec![Op::SwapOne {
            slot,
            from,
            to: bound,
        }],
    )?;
    let sheets = st.tools.cartography.sheets.clone();
    let walls = st.tools.cartography.walls.clone();
    commit_host(st, player, stage, sheets, walls, now, "指南针已绑定至磁石")?;
    Ok(Some(Used::Quiet(receipt_for(st, pos)?)))
}

fn frame_interact(
    st: &mut AuthorityState,
    player: PlayerId,
    pos: [Coord; 3],
    name: &str,
    now: u64,
) -> Result<Used> {
    let facing = match name
        .split_once(':')
        .and_then(|(_, s)| s.split_once(':'))
        .map(|(_, f)| f)
    {
        Some("east") => 1,
        Some("south") => 2,
        Some("west") => 3,
        _ => 0,
    };
    let mut walls = st.tools.cartography.walls.clone();
    if let Some(entry) = walls.get_mut(pos) {
        entry.rotation = (entry.rotation + 1) % 4;
        let rot = entry.rotation;
        let stage = st.players.plan_all(player, Vec::new())?;
        let sheets = st.tools.cartography.sheets.clone();
        commit_host(
            st,
            player,
            stage,
            sheets,
            walls,
            now,
            &format!("已旋转展示框（{rot}/4）"),
        )?;
        return Ok(Used::Quiet(receipt_for(st, pos)?));
    }
    let core = st.players.core(player).context("player missing")?;
    let Some(held) = core.active().held() else {
        return Ok(Used::Quiet(receipt_for(st, pos)?));
    };
    let reg = st.players.registry();
    let item_key = reg.get(held.item).key.clone();
    let map_id = if item_key == ITEM_FILLED_MAP {
        reg.entry(held, MAP_ID_KEY).and_then(|b| decode_map_id(&b))
    } else {
        None
    };
    let data = item_data_vec(reg, held);
    let stage = st
        .players
        .plan_all(
            player,
            vec![Op::Take {
                key: ResKey::new(item_key.clone(), data),
                count: 1,
            }],
        )
        .context("展示框取物失败")?;
    walls.set(
        pos,
        FrameEntry {
            facing,
            item_key: item_key.clone(),
            map_id,
            rotation: 0,
        },
    );
    let note = match map_id {
        Some(id) => format!("已在展示框挂上无边框地图 #{id}"),
        None => format!("已在展示框展示 {item_key}"),
    };
    let sheets = st.tools.cartography.sheets.clone();
    commit_host(st, player, stage, sheets, walls, now, &note)?;
    Ok(Used::Quiet(receipt_for(st, pos)?))
}

fn count_item(st: &AuthorityState, player: PlayerId, key: &str) -> u32 {
    let Some(core) = st.players.core(player) else {
        return 0;
    };
    let reg = st.players.registry();
    let Some(id) = reg.id(key) else {
        return 0;
    };
    (0..core.active().inv.len())
        .filter_map(|i| core.active().inv.get(i))
        .filter(|s| s.item == id)
        .map(|s| s.count)
        .sum()
}

/// 生成供客户端打开或刷新制图台窗口的 `cartography_ui:` 私有消息。
pub(super) fn cartography_ui_payload(
    st: &AuthorityState,
    player: PlayerId,
    pos: [Coord; 3],
) -> String {
    let (map_id, scale, locked, banners, explored) = held_map_id(st, player)
        .and_then(|(_, _, id)| st.tools.cartography.sheets.get(id).map(|s| (id, s)))
        .map_or((0, 0, 0, 0, 0), |(id, s)| {
            (
                id,
                s.scale,
                u8::from(s.locked),
                s.banners.len(),
                s.explored_count(),
            )
        });
    let paper = u8::from(count_item(st, player, ITEM_PAPER) > 0);
    let empty = u8::from(count_item(st, player, ITEM_EMPTY_MAP) > 0);
    let glass = u8::from(count_item(st, player, ITEM_GLASS_PANE) > 0);
    format!(
        "cartography_ui:{}|{}|{}|{map_id}|{scale}|{locked}|{banners}|{explored}|{paper}|{empty}|{glass}",
        pos[0], pos[1], pos[2]
    )
}

fn item_data_vec(
    reg: &mw_items::ItemRegistry,
    stack: mw_items::ItemStack,
) -> Vec<(String, Vec<u8>)> {
    stack
        .data
        .and_then(|d| reg.try_item_data(d))
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default()
}
