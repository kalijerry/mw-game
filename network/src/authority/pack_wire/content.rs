//! 自定义玩法包（[`mw_packs::server`]）的开服登记：方块、物品名和生物种类，接在内置包之后。

use super::super::block_table::BlockTable;
use anyhow::{anyhow, ensure, Result};
use mw_items::{Catalog, ItemRegistry};
use mw_packs::server::ServerPacks;
use mw_runtime::{ActorSpec, PackPlan};
use mw_world::{BlockId, BlockRegistry, Registry};
use std::sync::Arc;

/// 包里的方块接在存档方块表末尾；存档里已有的同名方块保留编号，换上包的完整定义。
pub(in crate::authority) fn prepare_blocks(
    custom: &ServerPacks,
    blocks: &mut Registry,
) -> Result<Registry> {
    let own = custom.blocks().map_err(|e| anyhow!("server pack: {e}"))?;
    for i in 1..own.len() as u32 {
        let Some(def) = own.def(BlockId(i)) else {
            continue;
        };
        let builtin = super::block_definitions()?.lookup(&def.name).is_some();
        ensure!(!builtin, "server pack block already exists: {}", def.name);
        match blocks.lookup(&def.name) {
            Some(id) => blocks.update(id, |d| *d = def.clone()),
            None => blocks.register(def.clone()).map(|_| ()),
        }
        .map_err(|e| anyhow!("server pack block: {e}"))?;
    }
    Ok(own)
}

/// 给规则表补上包方块的破坏规格；默认掉落是同名物品。
pub(in crate::authority) fn learn_blocks(
    table: &mut Arc<BlockTable>,
    own: &Registry,
    items: &ItemRegistry,
) {
    let Some(table) = Arc::get_mut(table) else {
        return;
    };
    for i in 1..own.len() as u32 {
        let id = BlockId(i);
        let Some(def) = own.def(id) else { continue };
        let drop = |name: &str| items.id(name).map(|_| name.to_owned());
        if let Some(spec) = mw_mod_terrain::break_spec_from(own, id, drop) {
            table.override_block(&def.name, spec, def.solid);
        }
    }
}

/// 存档自带的物品名表缺包里的物品时接在末尾，否则这些物品掉不到地上。
pub(in crate::authority) fn item_names(
    custom: &ServerPacks,
    saved: &[String],
) -> Result<Vec<String>> {
    let mut names = saved.to_vec();
    if !names.is_empty() {
        let mut catalog = Catalog::default();
        custom
            .append_items(&mut catalog)
            .map_err(|e| anyhow!("server pack items {e:?}"))?;
        for key in catalog.item_keys() {
            if !saved.iter().any(|n| n == key) {
                names.push(key.to_owned());
            }
        }
    }
    Ok(names)
}

/// 内置包和自定义包要登记的生物种类。
pub(in crate::authority) fn actor_kinds(
    plan: &PackPlan,
    custom: &ServerPacks,
) -> Vec<(&'static str, ActorSpec)> {
    let mut kinds = super::actor_kinds(plan);
    kinds.extend(custom.actor_kinds().into_iter().map(|k| (k.kind, k.spec)));
    kinds
}
