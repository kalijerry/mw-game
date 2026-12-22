//! 权威服务与 `sync::Publication` 之间的快照转换与物品名称表辅助函数。

use crate::sync::{Entity, Publication, Scene};
use anyhow::{ensure, Context, Result};
use mw_mod_drops::{DropView, DropsSnapshot};
use mw_wire::{encode_drop_payload, DropPayload, DropSeat, DROP_ENTITY_KIND};
use mw_world::{Chunk, ChunkPos, NameTable, CHUNK_SIZE};
use mw_worldgen::water_tone::chunk_water_tones;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(super) type PublicationMap = BTreeMap<ChunkPos, Arc<Publication>>;
pub(super) type PublishedDrops = BTreeMap<ChunkPos, BTreeMap<u64, Entity>>;

pub(super) fn build_items(explicit: &[String], snapshot: Option<&DropsSnapshot>) -> NameTable {
    if !explicit.is_empty() {
        return NameTable::from_names(explicit.to_vec());
    }
    let mut ids = BTreeSet::new();
    if let Some(snapshot) = snapshot {
        for d in &snapshot.drops {
            ids.insert(d.item);
        }
    }
    NameTable::from_names(
        ids.into_iter()
            .map(|id| format!("base:legacy_item_{id}"))
            .collect(),
    )
}

/// 大环上的一点（空间编号和格子坐标）此刻在主世界哪里；没有这座环时为 `None`。
pub(super) type Place<'a> = &'a dyn Fn(u32, [f32; 3]) -> Option<[f64; 3]>;

/// 毫米坐标。
fn mm(at: [f64; 3]) -> Result<[i32; 3]> {
    let mm = at.map(|p| (p * 1000.).floor());
    ensure!(
        mm.iter()
            .all(|&n| n >= f64::from(i32::MIN) && n <= f64::from(i32::MAX)),
        "drop outside scene range"
    );
    Ok(mm.map(|n| n as i32))
}

/// 一堆发在哪、另附的环上位置。环上的只在换区块时改主世界坐标，免得环一转就每刻重发。
fn seat(d: &DropView, place: Place<'_>) -> Result<Option<([i32; 3], Option<DropSeat>)>> {
    let Some(space) = d.space else {
        return Ok(Some((mm(d.pos.map(f64::from))?, None)));
    };
    let Some(at) = place(space, d.pos) else {
        return Ok(None);
    };
    let size = CHUNK_SIZE * 1000;
    let middle = mm(at)?.map(|n| n.div_euclid(size) * size + size / 2);
    let pos_mm = mm(d.pos.map(f64::from))?;
    Ok(Some((middle, Some(DropSeat { space, pos_mm }))))
}

pub(super) fn group_drops(
    snapshot: &DropsSnapshot,
    items: &NameTable,
    explicit: bool,
    place: Place<'_>,
) -> Result<BTreeMap<ChunkPos, BTreeMap<u64, Entity>>> {
    let mut out = BTreeMap::<_, BTreeMap<_, _>>::new();
    for d in &snapshot.drops {
        let Some((pos, seat)) = seat(d, place)? else {
            continue;
        };
        let [x, y, z] = pos.map(|n| n.div_euclid(CHUNK_SIZE * 1000));
        let slot = if explicit {
            ensure!(
                (d.item as usize) < items.names().len(),
                "drop item {} missing from item table",
                d.item
            );
            d.item
        } else {
            let key = format!("base:legacy_item_{}", d.item);
            items
                .names()
                .iter()
                .position(|n| n == &key)
                .with_context(|| format!("missing legacy item {key}"))? as u32
        };
        let data = encode_drop_payload(DropPayload {
            item_slot: slot,
            count: d.count,
            seat,
        });
        ensure!(
            out.entry(ChunkPos::new(x, y, z))
                .or_default()
                .insert(
                    d.id,
                    Entity {
                        kind: DROP_ENTITY_KIND,
                        pos,
                        data,
                    },
                )
                .is_none(),
            "duplicate drop"
        );
    }
    Ok(out)
}

pub(super) fn group_drops_in<F>(
    snapshot: &DropsSnapshot,
    items: &NameTable,
    explicit: bool,
    place: Place<'_>,
    mut keep: F,
) -> Result<PublishedDrops>
where
    F: FnMut(&ChunkPos) -> bool,
{
    let mut out = group_drops(snapshot, items, explicit, place)?;
    out.retain(|pos, _| keep(pos));
    Ok(out)
}

pub(super) fn build_publications(
    positions: &BTreeSet<ChunkPos>,
    (revision, seed): (u64, i64),
    chunks: &BTreeMap<ChunkPos, Chunk>,
    drops: Option<&DropsSnapshot>,
    blocks: &Arc<NameTable>,
    items: &Arc<NameTable>,
    explicit_items: bool,
) -> Result<(PublicationMap, PublishedDrops)> {
    let by_chunk = match drops {
        // 开服时环还没摆好，环上的留给第一刻的刷新。
        Some(snapshot) => group_drops_in(snapshot, items, explicit_items, &|_, _| None, |pos| {
            positions.contains(pos)
        })?,
        None => BTreeMap::new(),
    };
    let mut out = BTreeMap::new();
    for &pos in positions {
        let chunk = chunks
            .get(&pos)
            .with_context(|| format!("missing chunk {pos:?}"))?
            .clone();
        let mut scene = Scene {
            pos,
            revision,
            chunk,
            entities: by_chunk.get(&pos).cloned().unwrap_or_default(),
            tones: chunk_water_tones(seed, pos),
        };
        let items = super::drop_names::scoped(None, &mut scene, items)?;
        out.insert(
            pos,
            Arc::new(Publication::new_with_items(scene, blocks.clone(), items)?),
        );
    }
    Ok((out, by_chunk))
}
