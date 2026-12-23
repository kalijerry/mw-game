//! 进程内直传视图的构造与比较：注册表一致时直接共享服务端 `Arc<Scene>`，跳过编解码。
use super::{decode::unknown_blocks, Publication, View};
use anyhow::{bail, Result};
use mw_wire::{ItemTable, SessionTable};
use mw_world::{BlockId, BlockRegistry, IdRemap, NameTable};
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

/// 服务端编号换成本机编号的对照，两边逐位一致时为 `None`。要走一遍整张名称表，一批只算一次。
pub(crate) fn local_mapping(names: &NameTable, registry: &dyn BlockRegistry) -> Option<IdRemap> {
    if is_identity_blocks(names, registry) {
        return None;
    }
    Some(names.remap_to(registry)).filter(|m| !m.is_identity())
}

/// 检查服务端名称表与本机注册表是否逐位一致（零分配快路径；槽位 0 恒为空气）。
fn is_identity_blocks(names: &NameTable, registry: &dyn BlockRegistry) -> bool {
    let list = names.names();
    if list.len() != registry.len() {
        return false;
    }
    list.iter().enumerate().skip(1).all(|(i, name)| {
        registry
            .def(BlockId(i as u32))
            .is_some_and(|d| d.name == *name)
    })
}

impl View {
    /// 进程内直传视图：注册表一致时直接共享服务端 `Arc<Scene>`，跳过编解码和逐格复制。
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
