//! 供料终端：按装配台和机器分组的卡，放入与取下。

use crate::{card_stack, read_card, ItemNames, VaultNet, CARD_ENTRY};
use mw_items::{ItemRegistry, ItemStack};
use mw_vault::card::{Amount, CardKind};
use mw_vault::codec::decode_card;
use mw_vault::media::Medium;
use mw_vault_site::CARD_SLOTS;
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 供料终端上的一张卡：图标用主产物，提示里列出输入输出。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardView {
    /// 主产物的物品编号。
    pub output: u32,
    /// 输入的物品编号与数量。
    pub inputs: Vec<(u32, u64)>,
    /// 产物的物品编号与数量。
    pub outputs: Vec<(u32, u64)>,
    /// 输入的流体编号与毫升数。
    pub fluid_inputs: Vec<(u32, u64)>,
    /// 产物的流体编号与毫升数。
    pub fluid_outputs: Vec<(u32, u64)>,
}

/// 供料终端上的一组：一台装配台或一个供料口。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderView {
    /// 装配台或供料口的位置。
    pub pos: BlockPos,
    /// 组名：装配台，或供料口挨着的机器名。
    pub name: String,
    /// 放加工卡（供料口）还是装配卡（装配台）。
    pub processing: bool,
    /// 固定数量的卡位。
    pub cards: Vec<Option<CardView>>,
}

type SplitAmounts = (Vec<(u32, u64)>, Vec<(u32, u64)>);

fn split_amounts(list: &[Amount]) -> SplitAmounts {
    let mut items = Vec::new();
    let mut fluids = Vec::new();
    for a in list {
        match a.medium {
            Medium::Item => items.push((a.key, a.qty)),
            Medium::Fluid => fluids.push((a.key, a.qty)),
        }
    }
    (items, fluids)
}

fn card_view(items: &ItemRegistry, bytes: &[u8]) -> Option<CardView> {
    let c = decode_card(bytes, &ItemNames(items)).ok()?;
    let (inputs, fluid_inputs) = split_amounts(&c.inputs);
    let (outputs, fluid_outputs) = split_amounts(&c.outputs);
    let output = outputs.first().map_or(0, |&(k, _)| k);
    Some(CardView {
        output,
        inputs,
        outputs,
        fluid_inputs,
        fluid_outputs,
    })
}

/// 供料口挨着的第一台非库网方块的名称键（带窗口的方块或工厂机器）。
pub(crate) fn neighbor(
    world: &dyn BlockAccess,
    blocks: &dyn BlockRegistry,
    at: BlockPos,
) -> Option<String> {
    let steps = [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ];
    steps.into_iter().find_map(|d| {
        let id = world.block(at.offset(d))?;
        let def = blocks.def(id)?;
        let name = def.name.strip_prefix("base:").unwrap_or(&def.name);
        // 粉碎机这类工厂机器没有“可右键使用”的标记，按机器表认。
        let machine = def.usable || mw_machine::is_device_block(&def.name);
        (machine && !name.starts_with("vault_")).then(|| def.name.clone())
    })
}

impl VaultNet {
    /// 设置供料口本次运行的阻塞模式。开启后，目标机器的输入仓和输入罐都清空才推送加工批次。
    /// 新放置的供料口默认关闭。位置未加载或不是供料口时返回 `false`。
    pub fn set_feed_blocking(
        &mut self,
        pos: BlockPos,
        enabled: bool,
        world: &dyn BlockAccess,
        blocks: &dyn BlockRegistry,
    ) -> bool {
        let Some(block) = world.block(pos).and_then(|id| blocks.def(id)) else {
            return false;
        };
        if !block.name.ends_with("vault_port_feed") {
            return false;
        }
        if enabled {
            self.blocking_feed_ports.insert(pos);
        } else {
            self.blocking_feed_ports.remove(&pos);
        }
        true
    }

    /// 供料终端的分组，按组名再按位置排。`title` 把方块名换成显示名。
    pub fn providers_view(
        &mut self,
        term: BlockPos,
        items: &ItemRegistry,
        world: &dyn BlockAccess,
        blocks: &dyn BlockRegistry,
        title: &dyn Fn(&str) -> String,
    ) -> Vec<ProviderView> {
        let mut out: Vec<ProviderView> = self
            .site()
            .peers_of(term)
            .into_iter()
            .filter_map(|pos| self.provider_view(pos, items, world, blocks, title))
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name).then(a.pos.cmp(&b.pos)));
        out
    }

    /// `pos` 这一台装配台或供料口的卡位；别的方块为 `None`。
    pub fn provider_view(
        &mut self,
        pos: BlockPos,
        items: &ItemRegistry,
        world: &dyn BlockAccess,
        blocks: &dyn BlockRegistry,
        title: &dyn Fn(&str) -> String,
    ) -> Option<ProviderView> {
        let block = &blocks.def(world.block(pos)?)?.name;
        let processing = block.ends_with("vault_port_feed");
        if !processing && !block.ends_with("vault_assembler") {
            return None;
        }
        let named = processing
            .then(|| neighbor(world, blocks, pos))
            .flatten()
            .unwrap_or_else(|| block.clone());
        let stored = self.providers.get(pos);
        // 一张卡都没放过时库网里没有这一格的记录，卡位全空。
        let cards = (0..CARD_SLOTS)
            .map(|i| card_view(items, stored.and_then(|p| p.cards[i].as_deref())?))
            .collect();
        Some(ProviderView {
            pos,
            name: title(&named),
            processing,
            cards,
        })
    }

    /// 把手上的卡放进 `pos` 这个装配台或供料口的空位。卡的种类要和方块对得上。
    pub fn card_insert(
        &mut self,
        pos: BlockPos,
        slot: usize,
        stack: ItemStack,
        items: &ItemRegistry,
        world: &dyn BlockAccess,
        blocks: &dyn BlockRegistry,
    ) -> bool {
        let Some(block) = world.block(pos).and_then(|id| blocks.def(id)) else {
            return false;
        };
        let Some(card) = read_card(items, stack) else {
            return false;
        };
        let fits = match card.kind {
            CardKind::Process => block.name.ends_with("vault_port_feed"),
            CardKind::Assembly => block.name.ends_with("vault_assembler"),
        };
        let Some(bytes) = items.entry(stack, CARD_ENTRY).filter(|_| fits) else {
            return false;
        };
        self.providers.insert(pos, slot, bytes).is_ok()
    }

    /// 从方块里取下一张卡，变回卡物品。
    pub fn card_eject(
        &mut self,
        pos: BlockPos,
        slot: usize,
        items: &ItemRegistry,
    ) -> Option<ItemStack> {
        let bytes = self.providers.take(pos, slot)?;
        match card_stack(items, bytes.clone()) {
            Some(s) => Some(s),
            None => {
                let _ = self.providers.insert(pos, slot, bytes);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, Registry, World};

    #[test]
    fn a_factory_machine_beside_the_port_counts() {
        let mut blocks = Registry::new();
        let crusher = blocks.register(BlockDef::solid("base:crusher:south", 1));
        let crusher = crusher.unwrap();
        let mut world = World::new();
        world.insert_chunk(mw_world::ChunkPos::new(0, 0, 0), Default::default());
        let port = BlockPos::new(1, 1, 1);
        assert_eq!(neighbor(&world, &blocks, port), None);
        world.set_block(BlockPos::new(2, 1, 1), crusher);
        let found = neighbor(&world, &blocks, port);
        assert_eq!(found.as_deref(), Some("base:crusher:south"));
    }
}
