//! 带数据选取的容器载荷编解码、反嵌套校验与放回还原（仅创造模式）。

use super::super::super::state::AuthorityState;
use super::{MAX_PICK_DATA_BYTES, PICK_BLOCK_KEY, PICK_CONTAINER_KEY};
use anyhow::{anyhow, ensure, Context, Result};
use mw_coord::Coord;
use mw_items::{ItemData, ItemRegistry, ItemStack};
use mw_mod_containers::{Chest, Containers, ContainersStage, Write, MAX_SLOTS};
use mw_mod_player::Mode;
use mw_session::PlayerId;
use std::sync::Arc;

pub(super) fn encode_container_payload(
    items: &Arc<ItemRegistry>,
    chest: &Chest,
) -> Result<Vec<u8>> {
    ensure!(!chest.is_furnace(), "furnace payload copy not supported");
    ensure!(
        chest.slots().len() <= MAX_SLOTS as usize,
        "container too large"
    );
    for stack in chest.slots().iter().flatten() {
        if let Some(d) = stack.data.and_then(|id| items.try_item_data(id)) {
            ensure!(
                !d.contains_key(PICK_CONTAINER_KEY),
                "nested container payload refused"
            );
        }
    }
    let mut one = Containers::new(items.clone());
    one.insert([0, 0, 0], chest.clone());
    let bytes = one
        .encode()
        .map_err(|e| anyhow!("encode pick container: {e}"))?;
    ensure!(
        bytes.len() <= MAX_PICK_DATA_BYTES,
        "container payload exceeds limit"
    );
    Ok(bytes)
}

/// 判断手持物品与目标放置物品键一致且携带 `mw.pick.container` 载荷。
pub(in crate::authority) fn has_pick_payload(
    st: &AuthorityState,
    held: Option<ItemStack>,
    item_key: &str,
) -> bool {
    let Some(stack) = held else { return false };
    st.players.reg.get(stack.item).key == item_key
        && stack
            .data
            .and_then(|id| st.players.reg.try_item_data(id))
            .is_some_and(|d| d.contains_key(PICK_CONTAINER_KEY))
}

/// 建空容器并在创造模式持有合法 `mw.pick.container` 载荷时同事务还原内容。
pub(in crate::authority) fn create_and_restore(
    st: &AuthorityState,
    player: PlayerId,
    held: Option<ItemStack>,
    placed: &[([Coord; 3], mw_world::BlockId)],
    stage: &mut ContainersStage,
) -> Result<()> {
    st.chests
        .create_placed(&st.catalog.block_table, placed, stage)?;
    restore_picked_container(st, player, held, placed, stage)
}

/// 仅创造模式放置时，若手持物品带有合法 `mw.pick.container` 载荷，则同事务写入新建容器。
pub(in crate::authority) fn restore_picked_container(
    st: &AuthorityState,
    player: PlayerId,
    held: Option<ItemStack>,
    placed: &[([Coord; 3], mw_world::BlockId)],
    stage: &mut ContainersStage,
) -> Result<()> {
    let Some(core) = st.players.core(player) else {
        return Ok(());
    };
    if core.mode != Mode::Creative {
        return Ok(());
    }
    let Some(stack) = held else {
        return Ok(());
    };
    let items = st.players.reg.clone();
    let Some(data) = stack.data.and_then(|id| items.try_item_data(id)) else {
        return Ok(());
    };
    let Some(raw) = data.get(PICK_CONTAINER_KEY) else {
        return Ok(());
    };
    ensure!(
        raw.len() <= MAX_PICK_DATA_BYTES,
        "container payload exceeds limit"
    );
    let block_filter = data
        .get(PICK_BLOCK_KEY)
        .and_then(|b| std::str::from_utf8(b).ok());
    let decoded = decode_container_payload(&items, raw)?;
    for &(pos, block_id) in placed {
        if st.chests.containers.get(pos).is_some() {
            continue;
        }
        let Some(spec) = st.catalog.block_table.spec(block_id) else {
            continue;
        };
        if let Some(want) = block_filter {
            if want != spec.name {
                continue;
            }
        }
        let expected_slots = mw_mod_containers::drawer_spec(&spec.name)
            .map(|d| d.slots)
            .or_else(|| mw_mod_containers::lock_slots(&spec.name))
            .unwrap_or(0);
        if expected_slots != decoded.slots().len() {
            continue;
        }
        let write = if let Some(drawer) = mw_mod_containers::drawer_spec(&spec.name) {
            let flag = if drawer.converting {
                mw_mod_containers::CONVERT_FLAG
            } else {
                0
            };
            Write::Drawer(drawer.cap | flag, decoded.keyed())
        } else {
            Write::Image(decoded.keyed())
        };
        stage.put(pos, write);
    }
    Ok(())
}

fn decode_container_payload(items: &Arc<ItemRegistry>, raw: &[u8]) -> Result<Chest> {
    let decoded =
        Containers::decode(raw, items.clone()).map_err(|e| anyhow!("bad pick payload: {e}"))?;
    ensure!(
        decoded.len() == 1,
        "pick payload must contain one container"
    );
    let chest = decoded
        .get([0, 0, 0])
        .context("pick payload missing origin container")?;
    ensure!(!chest.is_furnace(), "furnace payload refused");
    ensure!(
        chest.slots().len() <= MAX_SLOTS as usize,
        "pick slot count exceeded"
    );
    for stack in chest.slots().iter().flatten() {
        let nested: Option<Arc<ItemData>> = stack.data.and_then(|id| items.try_item_data(id));
        if let Some(d) = nested {
            ensure!(
                !d.contains_key(PICK_CONTAINER_KEY),
                "nested container payload refused"
            );
        }
    }
    Ok(chest.clone())
}
