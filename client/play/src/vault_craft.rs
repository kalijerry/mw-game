//! 库网合成终端的合成接口：按 3×3 摆放或稳定 `recipe_id` 查配方，材料从库网与可选背包联合取料。
//!
//! 单机与联机共用 `mw_vault_host::craft_op` 规划与玩家背包差量应用，保证库存与槽位哈希完全一致。

use std::collections::{BTreeMap, HashMap};

use crate::game::VoxelGame;
use mw_items::{Grid, ItemId, ItemStack, PlayerInv};
use mw_vault::media::Medium;
use mw_vault::terminal::Terminal;
use mw_vault_host::{
    apply_player_craft_plan, max_vault_craft_batches, plan_vault_craft, VaultCraftConfig,
    VaultCraftError, VaultCraftPlan,
};
use mw_world::BlockPos;

/// 一次连续制作的上限。
const MAX_REPEAT: u32 = 64;

/// 合成区的摆放，每格一个物品编号。
pub type Pattern = [Option<u32>; 9];

/// 当前摆放能做出什么，以及联合料池里的材料够不够做一份。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CraftPreview {
    pub item: u32,
    pub count: u32,
    pub ready: bool,
}

fn grid_of(pattern: &Pattern) -> Grid {
    let mut g = Grid::new(3, 3);
    for (i, k) in pattern.iter().enumerate() {
        if let Some(k) = k {
            g.cells.set(i, Some(ItemStack::new(ItemId(*k), 1)));
        }
    }
    g
}

impl VoxelGame {
    /// 摆放对应的稳定配方标识；无匹配配方时为 `None`。
    pub fn vault_recipe_for_pattern(&self, pattern: &Pattern) -> Option<String> {
        Some(grid_of(pattern).find(self.recipes())?.id.clone())
    }

    /// 终端所在网络的完整物品现货快照（按物品稳定键）。终端不在线时为 `None`。
    pub fn vault_item_stock(&mut self, term: BlockPos) -> Option<BTreeMap<String, u64>> {
        let entries = self.vault_entries(term, &Terminal::default())?;
        let mut stock = BTreeMap::new();
        for e in entries {
            if e.medium == Medium::Item && e.count > 0 && (e.key as usize) < self.items().len() {
                let key = self.items().get(ItemId(e.key)).key.clone();
                let slot = stock.entry(key).or_insert(0u64);
                *slot = slot.saturating_add(e.count);
            }
        }
        Some(stock)
    }

    /// 摆放对应的配方：成品与各配料用量。没有配方时为 `None`。
    fn craft_plan(&self, pattern: &Pattern) -> Option<(ItemStack, Vec<ItemStack>)> {
        let recipe = grid_of(pattern).find(self.recipes())?;
        Some((recipe.output, recipe.ingredients()))
    }

    /// 摆放的成品预览（仅查库网库存）。终端不在线或没有对应配方时为 `None`。
    pub fn vault_craft_preview(
        &mut self,
        term: BlockPos,
        pattern: &Pattern,
    ) -> Option<CraftPreview> {
        let entries = self.vault_entries(term, &Terminal::default())?;
        let have: HashMap<u32, u64> = entries
            .iter()
            .filter(|e| e.medium == Medium::Item)
            .map(|e| (e.key, e.count))
            .collect();
        self.craft_preview_from(pattern, &have)
    }

    /// 同 [`Self::vault_craft_preview`]，现货由调用方给（联机时是服务端发来的终端内容）。
    pub fn craft_preview_from(
        &self,
        pattern: &Pattern,
        have: &HashMap<u32, u64>,
    ) -> Option<CraftPreview> {
        let (out, need) = self.craft_plan(pattern)?;
        let ready = need
            .iter()
            .all(|s| have.get(&s.item.0).copied().unwrap_or(0) >= u64::from(s.count));
        Some(CraftPreview {
            item: out.item.0,
            count: out.count,
            ready,
        })
    }

    /// 摆放的成品预览（汇总库网库存 + 玩家背包/行囊/副手）。终端不在线或无配方时为 `None`。
    pub fn vault_craft_preview_with_player(
        &mut self,
        term: BlockPos,
        pattern: &Pattern,
        player: &PlayerInv,
    ) -> Option<CraftPreview> {
        let recipe_id = self.vault_recipe_for_pattern(pattern)?;
        let recipe = self.recipes().get(&recipe_id)?.clone();
        let stock = self.vault_item_stock(term)?;
        let cfg = VaultCraftConfig {
            pull_player: true,
            overflow_to_vault: false,
        };
        let ready = plan_vault_craft(
            &[(recipe_id, 1)],
            self.items(),
            self.recipes(),
            &stock,
            player,
            cfg,
        )
        .is_ok();
        Some(CraftPreview {
            item: recipe.output.item.0,
            count: recipe.output.count,
            ready,
        })
    }

    /// 计算单条配方在联合料池与背包空位双重约束下的最大可执行批次数（上限 `MAX_REPEAT`）。
    pub fn vault_max_craft_batches(
        &mut self,
        term: BlockPos,
        recipe_id: &str,
        player: &PlayerInv,
        pull_player: bool,
    ) -> u32 {
        let Some(stock) = self.vault_item_stock(term) else {
            return 0;
        };
        let cfg = VaultCraftConfig {
            pull_player,
            overflow_to_vault: false,
        };
        max_vault_craft_batches(
            recipe_id,
            MAX_REPEAT,
            self.items(),
            self.recipes(),
            &stock,
            player,
            cfg,
        )
    }

    /// 单机原子执行库网终端单步或连锁合成（与服务端 `exec_vault/chain_craft.rs` 共用同一规划与背包逻辑）。
    pub fn vault_craft_steps(
        &mut self,
        term: BlockPos,
        steps: &[(String, u32)],
        player: &mut PlayerInv,
        pull_player: bool,
    ) -> Result<VaultCraftPlan, VaultCraftError> {
        let stock = self
            .vault_item_stock(term)
            .ok_or(VaultCraftError::EmptySteps)?;
        let cfg = VaultCraftConfig {
            pull_player,
            overflow_to_vault: false,
        };
        let plan = plan_vault_craft(steps, self.items(), self.recipes(), &stock, player, cfg)?;
        let mut taken: Vec<(u32, u32)> = Vec::new();
        for (key, &qty) in &plan.vault_take {
            let Some(id) = self.items().id(key) else {
                for (k, n) in taken {
                    self.vault_put_item(term, k, n);
                }
                return Err(VaultCraftError::UnknownRecipe(key.clone()));
            };
            let got = self.vault_take_item(term, id.0, qty);
            if got > 0 {
                taken.push((id.0, got));
            }
            if got < qty {
                for (k, n) in taken {
                    self.vault_put_item(term, k, n);
                }
                return Err(VaultCraftError::MissingMaterial {
                    item_key: key.clone(),
                    need: u64::from(qty),
                    have: u64::from(got),
                });
            }
        }
        if let Err(err) = apply_player_craft_plan(&plan, self.items(), player) {
            for (k, n) in taken {
                self.vault_put_item(term, k, n);
            }
            return Err(err);
        }
        Ok(plan)
    }

    /// 按摆放制作：从网络取料，返回成品（多份合并成一件堆叠，由调用方放进背包）。
    /// `all` 为真时连续做到材料用完或达到上限。一份也做不出时返回 `None`。
    pub fn vault_craft(
        &mut self,
        term: BlockPos,
        pattern: &Pattern,
        all: bool,
    ) -> Option<ItemStack> {
        let (out, need) = self.craft_plan(pattern)?;
        let mut made = 0u32;
        for _ in 0..if all { MAX_REPEAT } else { 1 } {
            let mut taken: Vec<(u32, u32)> = Vec::new();
            let mut short = false;
            for s in &need {
                let got = self.vault_take_item(term, s.item.0, s.count);
                if got > 0 {
                    taken.push((s.item.0, got));
                }
                if got < s.count {
                    short = true;
                    break;
                }
            }
            if short {
                for (k, n) in taken {
                    self.vault_put_item(term, k, n);
                }
                break;
            }
            made += 1;
        }
        (made > 0).then(|| ItemStack::new(out.item, out.count * made))
    }
}
