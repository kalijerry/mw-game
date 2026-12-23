//! 进程内直传视图的构造与比较。区块调色板编号一致时直接共享服务端 `Arc<Scene>`。
use super::{decode::unknown_blocks, Publication, View};
use anyhow::{bail, Result};
use mw_wire::{ItemTable, SessionTable};
use mw_world::{BlockRegistry, IdRemap, NameTable, AIR};
use std::sync::{Arc, Weak};

impl std::fmt::Debug for View {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("View")
            .field("scene", &self.scene)
            .field("tag", &self.tag)
            .field("has_source", &self.source.is_some())
            .field("block_table", &self.block_table)
            .field("item_table", &self.item_table)
            .field("local_items", &self.local_items)
            .finish()
    }
}

impl PartialEq for View {
    fn eq(&self, other: &Self) -> bool {
        if self.scene != other.scene
            || self.block_table != other.block_table
            || self.item_table != other.item_table
            || self.local_items != other.local_items
        {
            return false;
        }
        match (self.tag, other.tag, &self.source, &other.source) {
            (Some(a), Some(b), _, _) => a == b,
            (None, None, Some(a), Some(b)) => Weak::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Eq for View {}

/// 仅当这块的调色板需要换号时才返回对照表。同一批首次遇到异号才按名称建表。
pub(crate) fn local_mapping<'a>(
    pub_: &Publication,
    registry: &dyn BlockRegistry,
    cache: &'a mut Option<(Arc<NameTable>, IdRemap)>,
) -> Option<&'a IdRemap> {
    let names = pub_.names();
    let palette = pub_.scene().chunk.palette();
    if !matches!(cache, Some((known, _)) if Arc::ptr_eq(known, names)) {
        // 两边可能只在工业方块等处异号。共享时连已空的调色板项也要保持原样。
        if palette.iter().all(|&id| {
            id == AIR
                || registry
                    .def(id)
                    .is_some_and(|d| names.names().get(id.0 as usize) == Some(&d.name))
        }) {
            return None;
        }
        *cache = Some((Arc::clone(names), names.remap_to(registry)));
    }
    let (_, mapping) = cache.as_ref()?;
    palette
        .iter()
        .any(|&b| mapping.apply(b) != b)
        .then_some(mapping)
}

impl View {
    /// 进程内直传视图。无需换号时直接共享服务端 `Arc<Scene>`。
    pub(crate) fn from_publication(
        pub_: &Arc<Publication>,
        (block_table, item_table): (SessionTable, ItemTable),
        mapping: Option<&IdRemap>,
    ) -> Result<Self> {
        let scene = match mapping {
            None => Arc::clone(pub_.scene()),
            Some(mapping) => {
                let mut scene = (**pub_.scene()).clone();
                if scene.chunk.present().any(|b| !mapping.knows(b)) {
                    bail!(unknown_blocks(mapping));
                }
                scene.chunk.remap_blocks(|b| mapping.apply(b));
                Arc::new(scene)
            }
        };
        Ok(Self {
            scene,
            tag: None,
            source: Some(Arc::downgrade(pub_)),
            block_table,
            item_table,
            local_items: None,
        })
    }

    /// 判断本视图是否直接来源于同一份服务端发布对象。
    pub(crate) fn matches_publication(&self, pub_: &Arc<Publication>) -> bool {
        self.source
            .as_ref()
            .and_then(Weak::upgrade)
            .is_some_and(|w| Arc::ptr_eq(&w, pub_))
    }

    /// 这一版场景的摘要，成批或单块复查时报给服务端。
    pub(crate) fn tag(&self) -> [u8; 32] {
        self.tag
            .or_else(|| self.source.as_ref()?.upgrade()?.tag().ok())
            .unwrap_or([0; 32])
    }
}
