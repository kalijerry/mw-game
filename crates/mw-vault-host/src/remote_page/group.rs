//! 从 `remote_page` 拆出：供料终端分组与单台装配台/供料口的远端换算。

use super::{Named, RemoteCard, RemoteProvider, VaultNet};
use mw_items::{ItemId, ItemRegistry};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

impl VaultNet {
    pub(super) fn remote_providers(
        &mut self,
        pos: BlockPos,
        items: &ItemRegistry,
        world: &dyn BlockAccess,
        blocks: &dyn BlockRegistry,
    ) -> Vec<RemoteProvider> {
        self.providers_view(pos, items, world, blocks, &|block| block.to_owned())
            .into_iter()
            .map(|p| remote_group(items, p))
            .collect()
    }

    pub(super) fn remote_provider(
        &mut self,
        pos: BlockPos,
        items: &ItemRegistry,
        world: &dyn BlockAccess,
        blocks: &dyn BlockRegistry,
    ) -> Option<RemoteProvider> {
        // 自己的窗口用本身的名字，挨着什么写在状态行里。
        let own = blocks.def(world.block(pos)?)?.name.clone();
        let view = self.provider_view(pos, items, world, blocks, &|_| own.clone())?;
        Some(remote_group(items, view))
    }
}

fn remote_group(items: &ItemRegistry, p: crate::ProviderView) -> RemoteProvider {
    let named = |list: Vec<(u32, u64)>| -> Named {
        list.into_iter()
            .filter(|(k, _)| (*k as usize) < items.len())
            .map(|(k, n)| (items.get(ItemId(k)).key.clone(), n))
            .collect()
    };
    let fluid_named = |list: Vec<(u32, u64)>| -> Named {
        list.into_iter().map(|(k, n)| (k.to_string(), n)).collect()
    };
    RemoteProvider {
        pos: [p.pos.x, p.pos.y, p.pos.z],
        block: p.name,
        cards: p
            .cards
            .into_iter()
            .map(|c| {
                c.map(|c| RemoteCard {
                    inputs: named(c.inputs),
                    outputs: named(c.outputs),
                    fluid_inputs: fluid_named(c.fluid_inputs),
                    fluid_outputs: fluid_named(c.fluid_outputs),
                })
            })
            .collect(),
    }
}
