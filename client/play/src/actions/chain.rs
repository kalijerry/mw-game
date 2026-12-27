//! 按住连锁键挖掘在本机的一侧：记按键、数“将挖 N 格”。带出哪些格子由服务端决定。

use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_actions::chain::{chains, extra_wear, select, ChainRules};
use mw_player::{FrameInput, Hit};
use mw_world::{can_harvest, BlockPos, BlockRegistry};

/// 连锁挖掘的本机状态。
#[derive(Default)]
pub(crate) struct ChainState {
    rules: ChainRules,
    held: bool,
    preview: Option<u32>,
}

impl ChainState {
    /// 进局时按本局版本开关规则，和服务端读的是同一份。
    pub(crate) fn for_edition(edition: mw_packs::Edition) -> Self {
        Self {
            rules: mw_actions::chain::ChainRules::switched(edition.settings().rules.chain_mining),
            ..Self::default()
        }
    }
}

impl VoxelGame {
    /// 换上连锁挖掘规则，默认关闭。要和服务端用的一致。
    pub fn set_chain_rules(&mut self, rules: ChainRules) {
        self.chain.rules = rules;
    }

    /// 连锁键是否按着，宿主每帧报一次。
    pub fn set_chain_held(&mut self, held: bool) {
        self.chain.held = held;
    }

    /// 按着连锁键对准可连锁的方块时，这一下一共会挖几格。
    pub fn chain_preview(&self) -> Option<u32> {
        self.chain.preview
    }

    /// 手上这件东西实际生效的连锁规则。
    fn chain_rules(&self, survival: Option<&Survival<'_>>) -> ChainRules {
        self.chain.rules.holding(held_name(survival))
    }

    /// 按着键，且版本开了连锁或手上是连锁工具：挖掘要按连锁发给服务端。
    pub(crate) fn chaining(&self, survival: Option<&Survival<'_>>) -> bool {
        self.chain.held && self.chain_rules(survival).enabled
    }

    /// 按服务端同一套选格在本机数一遍。领地和编辑权本机不知道，可能数多。
    pub(crate) fn update_chain_preview(
        &mut self,
        target: Option<Hit>,
        input: &FrameInput,
        survival: Option<&Survival<'_>>,
    ) {
        self.chain.preview = self
            .chaining(survival)
            .then(|| self.count_chain(target?, input, survival))
            .flatten();
    }

    fn count_chain(
        &self,
        hit: Hit,
        input: &FrameInput,
        survival: Option<&Survival<'_>>,
    ) -> Option<u32> {
        let origin = [hit.cell.x, hit.cell.y, hit.cell.z];
        let at = |c: [mw_world::Coord; 3]| self.block(BlockPos::new(c[0], c[1], c[2]));
        let kind = at(origin)?;
        if !chains(&self.registry.def(kind)?.name) {
            return None;
        }
        let own = survival.filter(|s| s.mode == Mode::Survival);
        let rules = self.chain_rules(survival);
        let mut max = rules.extra_limit();
        if let Some(s) = own {
            if !can_harvest(self.registry.harvest(kind), input.held_tool) {
                return Some(1);
            }
            let hunger = self.hunger_view();
            let fed = rules.fed_cells(hunger.bar, hunger.saturation, 0);
            // 工具每格扣一点；点中那格先扣，剩下的才够带别的。
            let worn = s.inv.held().and_then(|h| {
                s.items.get(h.item).tool?;
                s.items.tool_durability(h)
            });
            // 每格扣 `cost`，剩 1 点也能挖完最后一格。
            let cost = 1 + extra_wear(held_name(survival));
            let tool = worn.map_or(max, |(left, _)| {
                left.saturating_sub(cost).div_ceil(cost) as usize
            });
            max = max.min(fed).min(tool);
        }
        let cells = select(origin, max, |c| at(c) == Some(kind));
        u32::try_from(cells.len() + 1).ok()
    }
}

fn held_name<'a>(survival: Option<&'a Survival<'_>>) -> Option<&'a str> {
    let s = survival?;
    s.inv.held().map(|h| s.items.get(h.item).key.as_str())
}
