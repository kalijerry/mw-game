//! 制图域核心操作：地表采样、开图、行走更新与制图台原子交易。

use super::{DOMAIN, WRITER};
use crate::authority::hand_use::campfire::{block_at, terrain};
use crate::authority::handoff::Ledger;
use crate::authority::handoff_hook::Part;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{anyhow, ensure, Context, Result};
use mw_coord::{coord, Coord};
use mw_journal::Handoff;
use mw_map::{color_of, decode_map_id, encode_map_id, Column, MapSource, MAP_ID_KEY};
use mw_mod_player::Op;
use mw_runtime::action::ResKey;
use mw_sandbox::cartography::{
    is_cartography_table, CartographyOp, ITEM_EMPTY_MAP, ITEM_FILLED_MAP,
};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, CHUNK_SIZE};

const EXPLORE_RADIUS: i32 = 32;

struct TerrainSource<'a> {
    snap: &'a TerrainSnapshot,
    names: &'a [String],
}

impl MapSource for TerrainSource<'_> {
    fn column(&self, x: Coord, z: Coord, near_y: i32) -> Option<Column> {
        let top = Coord::from(near_y) + 48;
        let bottom = Coord::from(near_y) - 64;
        let cx = x.div_euclid(coord(CHUNK_SIZE));
        let cz = z.div_euclid(coord(CHUNK_SIZE));
        let mut saw_chunk = false;
        let mut water = 0u8;
        for y in (bottom..=top).rev() {
            let cp = ChunkPos::new(cx, y.div_euclid(coord(CHUNK_SIZE)), cz);
            if !self.snap.chunks.contains_key(&cp) {
                continue;
            }
            saw_chunk = true;
            let Some(id) = block_at(self.snap, [x, y, z]) else {
                continue;
            };
            if id.0 == 0 {
                continue;
            }
            let name = self.names.get(id.0 as usize).map_or("", String::as_str);
            if name.contains("water") {
                water = water.saturating_add(1);
                continue;
            }
            return Some(Column {
                height: y as i32,
                color: color_of(name),
                water,
            });
        }
        saw_chunk.then_some(Column {
            height: bottom as i32,
            color: [96, 148, 64],
            water,
        })
    }
}

pub(super) fn held_map_id(st: &AuthorityState, player: PlayerId) -> Option<(u16, ResKey, u64)> {
    let core = st.players.core(player)?;
    let slot = core.active().selected as u16;
    let stack = core.active().held()?;
    let reg = st.players.registry();
    if reg.get(stack.item).key != ITEM_FILLED_MAP {
        return None;
    }
    let bytes = reg.entry(stack, MAP_ID_KEY)?;
    let id = decode_map_id(&bytes)?;
    let data = vec![(MAP_ID_KEY.to_owned(), bytes)];
    Some((slot, ResKey::new(ITEM_FILLED_MAP, data), id))
}

pub(super) fn receipt_for(st: &AuthorityState, pos: [Coord; 3]) -> Result<CommandReceipt> {
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let (revision, t) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    Ok(CommandReceipt {
        chunk: ChunkPos::new(x, y, z),
        revision,
        placements: t.placements,
    })
}

pub(super) fn commit_host(
    st: &mut AuthorityState,
    player: PlayerId,
    stage: mw_mod_player::PlayerStage,
    sheets: mw_map::MapSheetStore,
    walls: mw_map::WallFrameStore,
    now: u64,
    note: &str,
) -> Result<()> {
    let next_rev = st.tools.cartography.rev + 1;
    let part = Part {
        name: DOMAIN.to_owned(),
        pre: st.tools.cartography.rev,
        post: next_rev,
        stage: st.tools.cartography.staged_bytes(next_rev, &sheets, &walls),
    };
    let mut parts = vec![part];
    parts.extend(st.player_part(player, &stage));
    let who = (
        PlayerId(WRITER),
        OpId(next_rev),
        st.world.now_ms(),
        Digest(0),
    );
    st.log_parts(Ledger::Server, who, Handoff::None, parts, &[])?;
    st.tools.cartography.rev = next_rev;
    st.tools.cartography.dirty = true;
    st.tools.cartography.sheets = sheets;
    st.tools.cartography.walls = walls;
    st.players.commit_player(player, stage, now);
    let _ = st.online.chat.tell(player, note.into());
    Ok(())
}

/// 将主手空白地图开启为持久编号地图并采样初始周围地表。
pub(super) fn activate_blank_map(
    st: &mut AuthorityState,
    player: PlayerId,
    now: u64,
) -> Result<()> {
    let core = st.players.core(player).context("player missing")?;
    let slot = core.active().selected as u16;
    let held = core.active().held().context("手上没有空白地图")?;
    ensure!(
        st.players.registry().get(held.item).key == ITEM_EMPTY_MAP,
        "手上不是空白地图"
    );
    let feet = st.player_feet(player).context("player position missing")?;
    let [x, y, z] = feet.map(|v| v.floor() as Coord);
    let dim = st.route.dims.current(player).dim.as_str().to_owned();
    let mut sheets = st.tools.cartography.sheets.clone();
    let id = sheets.create_sheet(dim, x, z, 0).map_err(|e| anyhow!(e))?;
    if let Ok(snap) = terrain(st) {
        let src = TerrainSource {
            snap,
            names: &st.catalog.block_names,
        };
        if let Some(sheet) = sheets.get_mut(id) {
            sheet.paint_around(&src, x, z, y as i32, EXPLORE_RADIUS);
        }
    }
    let from = ResKey::plain(ITEM_EMPTY_MAP);
    let to = ResKey::new(
        ITEM_FILLED_MAP,
        vec![(MAP_ID_KEY.to_owned(), encode_map_id(id))],
    );
    let stage = st
        .players
        .plan_all(player, vec![Op::SwapOne { slot, from, to }])
        .context("背包无法接收新地图")?;
    let walls = st.tools.cartography.walls.clone();
    commit_host(
        st,
        player,
        stage,
        sheets,
        walls,
        now,
        &format!("已绘制编号地图 #{id}（1:1）"),
    )
}

/// 按玩家当前权威位置更新手中未锁定编号地图（同编号分身与挂墙展示框自动共享）。
pub(super) fn explore_held_map(st: &mut AuthorityState, player: PlayerId) -> Result<()> {
    let Some((_, _, id)) = held_map_id(st, player) else {
        return Ok(());
    };
    let dim = st.route.dims.current(player).dim.as_str().to_owned();
    let Some(feet) = st.player_feet(player) else {
        return Ok(());
    };
    let [x, y, z] = feet.map(|v| v.floor() as Coord);
    let snap = terrain(st)?;
    let names = &st.catalog.block_names;
    let src = TerrainSource { snap, names };
    let mut sheet = match st.tools.cartography.sheets.get(id) {
        Some(s) if !s.locked && s.dim == dim => s.clone(),
        _ => return Ok(()),
    };
    if sheet.paint_around(&src, x, z, y as i32, EXPLORE_RADIUS) {
        st.tools.cartography.sheets.insert(sheet);
        // 探索像素增量不推进日志修订号 rev，避免夹在两条日志之间破坏重放。
        st.tools.cartography.dirty = true;
    }
    Ok(())
}

/// 制图台三类原子交易：放大（纸张）、复制分身（空白地图，共享同一 `map.id`）、锁定（玻璃板）。
pub(super) fn cartography_craft(
    st: &mut AuthorityState,
    player: PlayerId,
    pos: [Coord; 3],
    op: CartographyOp,
    now: u64,
) -> Result<()> {
    ensure!(
        crate::authority::factory_query::in_reach(st, player, pos),
        "够不着制图台"
    );
    let block_name =
        block_at(terrain(st)?, pos).and_then(|id| st.catalog.block_names.get(id.0 as usize));
    ensure!(
        block_name.is_some_and(|n| is_cartography_table(n)),
        "那里没有放置制图台"
    );
    let (slot, map_key, map_id) = held_map_id(st, player).context("请先手持编号地图")?;
    let mut sheets = st.tools.cartography.sheets.clone();
    let (ops, note) = match op {
        CartographyOp::ScaleUp => {
            let new_id = sheets.scale_up(map_id).map_err(|e| anyhow!(e))?;
            let scale = sheets.get(new_id).map_or(0, |s| s.scale);
            let out_key = ResKey::new(
                ITEM_FILLED_MAP,
                vec![(MAP_ID_KEY.to_owned(), encode_map_id(new_id))],
            );
            (
                vec![
                    Op::Take {
                        key: ResKey::plain(op.material_key()),
                        count: 1,
                    },
                    Op::SwapOne {
                        slot,
                        from: map_key,
                        to: out_key,
                    },
                ],
                format!("地图已放大为 #{new_id}（1:{}）", 1_u32 << scale),
            )
        }
        CartographyOp::Clone => (
            vec![
                Op::Take {
                    key: ResKey::plain(op.material_key()),
                    count: 1,
                },
                Op::Give {
                    key: map_key,
                    count: 1,
                },
            ],
            format!("已复制地图 #{map_id}（分身共享动态更新）"),
        ),
        CartographyOp::Lock => {
            let locked_id = sheets.lock_copy(map_id).map_err(|e| anyhow!(e))?;
            let out_key = ResKey::new(
                ITEM_FILLED_MAP,
                vec![(MAP_ID_KEY.to_owned(), encode_map_id(locked_id))],
            );
            (
                vec![
                    Op::Take {
                        key: ResKey::plain(op.material_key()),
                        count: 1,
                    },
                    Op::SwapOne {
                        slot,
                        from: map_key,
                        to: out_key,
                    },
                ],
                format!("已生成锁定地图 #{locked_id}，地形变动不再覆盖"),
            )
        }
    };
    let stage = st
        .players
        .plan_all(player, ops)
        .context("制图材料不足或背包已满")?;
    let walls = st.tools.cartography.walls.clone();
    commit_host(st, player, stage, sheets, walls, now, &note)?;
    let payload = super::world_use::cartography_ui_payload(st, player, pos);
    let _ = st.online.chat.tell(player, payload);
    Ok(())
}
