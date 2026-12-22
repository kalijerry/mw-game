//! 场景回复帧序列的解码与只追加名称表校验；掉落物解码见 `decode_drops`。
use super::{take, wire, Entity, Scene};
use crate::snapshot::Transfer;
use anyhow::{bail, ensure, Context, Result};
use mw_wire::{
    apply_delta, decode_delta, decode_entities, decode_full, decode_item_table, decode_table, open,
    EntityOp, ItemTable, ItemTableUpdate, Kind, SessionTable, TableUpdate, WireError, MAX_FRAME,
    SPECTACLE_ENTITY_KIND,
};
use mw_world::{BlockId, BlockRegistry, ChunkPos, IdRemap, WaterTones};
use std::collections::BTreeMap;

use super::decode_drops::remap_drop;

/// 一块地形装不上的原因。只列前几个名称，存档里可能有很多。
fn unknown_blocks(mapping: &IdRemap) -> String {
    let names = mapping.missing();
    let more = if names.len() > 4 { " 等" } else { "" };
    let shown = names[..names.len().min(4)].join("、");
    format!("区块用到了本机没有的方块，服务端多出的有 {shown}{more}")
}

/// 经校验的不可变视图，缓存须按服务器、世界、玩家和本地方块/物品注册表隔离。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub(super) scene: Scene,
    pub(super) tag: [u8; 32],
    pub(super) block_table: SessionTable,
    pub(super) item_table: ItemTable,
    pub(super) local_items: Option<Vec<String>>,
}

impl View {
    /// 当前场景里的大型设备景象，认不出的略过。
    pub fn spectacles(&self) -> impl Iterator<Item = mw_world::spectacle::Spectacle> + '_ {
        self.scene
            .entities
            .values()
            .filter(|e| e.kind == SPECTACLE_ENTITY_KIND)
            .filter_map(|e| mw_wire::decode_spectacle(e.pos, &e.data))
    }

    /// 读取已重映射的场景。
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// 读取已同步的只追加方块名称表。
    pub fn block_table(&self) -> &SessionTable {
        &self.block_table
    }

    /// 读取已同步的只追加物品名称表。
    pub fn item_table(&self) -> &ItemTable {
        &self.item_table
    }
}

fn next<'a>(input: &mut &'a [u8]) -> Result<(Kind, &'a [u8])> {
    let len = u32::from_le_bytes(take(input)?) as usize;
    ensure!(len <= MAX_FRAME, "oversized frame");
    let (head, rest) = input.split_at_checked(len).context("missing scene frame")?;
    *input = rest;
    let (_, kind, payload) = wire(open(head))?;
    Ok((kind, payload))
}

struct Header<'a> {
    blocks: Option<TableUpdate>,
    items: Option<ItemTableUpdate>,
    tones: Option<WaterTones>,
    kind: Kind,
    body: &'a [u8],
}

fn read_header_tables<'a>(bytes: &mut &'a [u8]) -> Result<Header<'a>> {
    let mut blocks: Option<TableUpdate> = None;
    let mut items: Option<ItemTableUpdate> = None;
    let mut tones: Option<WaterTones> = None;
    loop {
        let (kind, body) = next(bytes)?;
        match kind {
            Kind::Table => {
                ensure!(blocks.is_none(), "duplicate block table frame");
                blocks = Some(wire(decode_table(body))?);
            }
            Kind::ItemTable => {
                ensure!(items.is_none(), "duplicate item table frame");
                items = Some(wire(decode_item_table(body))?);
            }
            Kind::WaterTones => {
                ensure!(tones.is_none(), "duplicate water tone frame");
                tones = Some(body.try_into().context("bad water tone frame")?);
            }
            _ => {
                return Ok(Header {
                    blocks,
                    items,
                    tones,
                    kind,
                    body,
                });
            }
        }
    }
}

pub(super) fn decode(
    mut bytes: &[u8],
    pos: ChunkPos,
    base: Option<&View>,
    registry: &dyn BlockRegistry,
    local_items: Option<&[String]>,
) -> Result<(Transfer, View)> {
    let tag = take(&mut bytes)?;
    if bytes.is_empty() {
        let local = base.filter(|v| v.tag == tag).context("missing base")?;
        return Ok((Transfer::Unchanged, local.clone()));
    }
    let Header {
        blocks: block_upd,
        items: item_upd,
        tones,
        kind: chunk_kind,
        body: chunk_body,
    } = read_header_tables(&mut bytes)?;
    let (how, base_rev, mut scene, block_table, item_table) = match chunk_kind {
        Kind::ChunkFull => {
            let mut bt = SessionTable::new();
            let u = block_upd.context("expected name table")?;
            ensure!(u.base_len == 0, "full block table must start at 0");
            wire(bt.apply(&u))?;
            let mut it = ItemTable::new();
            if let Some(u) = item_upd {
                ensure!(u.base_len == 0, "full item table must start at 0");
                wire(it.apply(&u))?;
            }
            let mapping = bt.remap_to(registry);
            let full = match decode_full(chunk_body, bt.len(), &mapping) {
                Err(WireError::UnknownBlock(_)) => bail!(unknown_blocks(&mapping)),
                other => wire(other)?,
            };
            ensure!(full.pos == pos, "wrong scene");
            let scene = Scene {
                pos,
                revision: full.rev,
                chunk: full.chunk,
                entities: BTreeMap::new(),
                tones,
            };
            (Transfer::Full, 0, scene, bt, it)
        }
        Kind::ChunkDelta => {
            let prev = base.context("missing chunk base")?;
            let mut bt = prev.block_table.clone();
            if let Some(u) = block_upd {
                ensure!(u.base_len > 0, "delta block table cannot reset");
                wire(bt.apply(&u))?;
            }
            let mut it = prev.item_table.clone();
            if let Some(u) = item_upd {
                ensure!(u.base_len == it.len(), "delta item table gap");
                wire(it.apply(&u))?;
            }
            let mapping = bt.remap_to(registry);
            let delta = wire(decode_delta(chunk_body, bt.len()))?;
            ensure!(
                delta.runs.iter().all(|r| mapping.knows(BlockId(r.block))),
                unknown_blocks(&mapping)
            );
            let mut local = prev.scene.clone();
            ensure!(
                delta.pos == pos && local.revision == delta.base_rev,
                "chunk gap"
            );
            apply_delta(&mut local.chunk, &delta, &mapping);
            local.revision = delta.new_rev;
            (Transfer::Delta, delta.base_rev, local, bt, it)
        }
        _ => bail!("expected a chunk frame"),
    };
    let (kind, body) = next(&mut bytes)?;
    ensure!(kind == Kind::Entity && bytes.is_empty(), "bad entity frame");
    let changes = wire(decode_entities(body))?;
    ensure!(
        changes.base_rev == base_rev && changes.new_rev == scene.revision,
        "scene version mismatch"
    );
    let item_remap = local_items.map(|names| item_table.remap_to(names));
    for op in changes.ops {
        match op {
            EntityOp::Spawn {
                id,
                kind,
                pos,
                data,
            } => {
                let data = remap_drop(kind, data, &item_table, item_remap.as_ref())?;
                ensure!(
                    scene
                        .entities
                        .insert(id, Entity { kind, pos, data })
                        .is_none(),
                    "duplicate spawn"
                );
            }
            EntityOp::Move { id, pos } => {
                scene.entities.get_mut(&id).context("unknown mover")?.pos = pos
            }
            EntityOp::Data { id, data } => {
                let entity = scene.entities.get_mut(&id).context("unknown entity")?;
                entity.data = remap_drop(entity.kind, data, &item_table, item_remap.as_ref())?;
            }
            EntityOp::Despawn { id } => {
                scene.entities.remove(&id).context("unknown despawn")?;
            }
        }
    }
    Ok((
        how,
        View {
            scene,
            tag,
            block_table,
            item_table,
            local_items: local_items.map(|s| s.to_vec()),
        },
    ))
}
