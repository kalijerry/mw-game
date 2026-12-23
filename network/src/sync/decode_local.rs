//! 进程内直传视图的构造与比较：注册表一致时直接共享服务端 `Arc<Scene>`，跳过编解码。
use super::{decode::unknown_blocks, Publication, View};
use anyhow::{bail, Result};
use mw_wire::{ItemTable, SessionTable};
use mw_world::{BlockId, BlockRegistry, NameTable};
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
        match (&self.source, &other.source) {
            (Some(a), Some(b)) if Weak::ptr_eq(a, b) => return true,
            _ => {}
        }
        let tag_of = |v: &Self| v.tag.or_else(|| v.source.as_ref()?.upgrade()?.tag().ok());
        tag_of(self) == tag_of(other)
    }
}

impl Eq for View {}

/// 检查服务端名称表与本机注册表是否逐位一致（零分配快路径）。
pub(crate) fn is_identity_blocks(names: &NameTable, registry: &dyn BlockRegistry) -> bool {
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
        identity: bool,
        registry: &dyn BlockRegistry,
    ) -> Result<Self> {
        let scene = if identity {
            Arc::clone(pub_.scene())
        } else {
            let mapping = pub_.names().remap_to(registry);
            let mut scene = (**pub_.scene()).clone();
            if scene.chunk.present().any(|b| !mapping.knows(b)) {
                bail!(unknown_blocks(&mapping));
            }
            if !mapping.is_identity() {
                scene.chunk.remap_blocks(|b| mapping.apply(b));
            }
            Arc::new(scene)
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
