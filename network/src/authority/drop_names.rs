//! 掉落物的物品名称表。世界用服务端完整的物品目录，编号与单机一致；
//! 发给客户端的每个区块只带自己那几堆用到的名字，免得每个区块都背一整份目录。
use crate::sync::{Entity, Publication, Scene};
use anyhow::{Context, Result};
use mw_items::ItemRegistry;
use mw_wire::{decode_drop_payload, encode_drop_payload, DropPayload, DROP_ENTITY_KIND};
use mw_world::NameTable;
use std::sync::Arc;

/// 存档没有声明物品名称表时用的表：下标就是物品编号。
pub(super) fn of_catalog(items: &ItemRegistry) -> Vec<String> {
    let name = |id| format!("base:{}", items.get(id).key);
    items.ids().map(name).collect()
}

/// 把场景里掉落物的物品下标从全表 `items` 换成区块自己的表，返回那张表。
/// 接着上一版 `base` 的往后加，差量才接得上。
pub(super) fn scoped(
    base: Option<&Publication>,
    scene: &mut Scene,
    items: &NameTable,
) -> Result<Arc<NameTable>> {
    let old = base.map(|b| b.items().clone()).unwrap_or_default();
    let mut names = old.names().to_vec();
    for Entity { kind, data, .. } in scene.entities.values_mut() {
        if *kind != DROP_ENTITY_KIND {
            continue;
        }
        let drop = decode_drop_payload(data, items.names().len() as u32)
            .map_err(|e| anyhow::anyhow!("drop payload {e:?}"))?;
        let name = items.names().get(drop.item_slot as usize);
        let name = name.context("drop item has no name")?;
        let slot = names.iter().position(|n| n == name).unwrap_or_else(|| {
            names.push(name.clone());
            names.len() - 1
        });
        *data = encode_drop_payload(DropPayload {
            item_slot: slot as u32,
            ..drop
        })
        .to_vec();
    }
    if names.len() == old.names().len() {
        return Ok(old);
    }
    Ok(Arc::new(NameTable::from_names(names)))
}
