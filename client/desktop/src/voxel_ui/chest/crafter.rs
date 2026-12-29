//! 合成器窗口里和配方有关的部分：状态、淡影、配方列表和三个按钮。

use mw_items::{Inventory, ItemId, ItemRegistry, ItemStack, Recipe, RecipeRegistry};
use mw_play::{recipe_memory, ContainerOp, CrafterMemory, VoxelGame};
use mw_ui::i18n::{item_def_name, tr};
use mw_ui::machine::Tone;
use mw_ui::machine_recipe::{RecipeOption, RecipePick};
use std::rc::Rc;
use std::sync::Arc;

/// 合成格格数，也是成品格的下标。
const OUTPUT: usize = 9;

/// 一帧的合成器状态。
pub(super) struct Panel {
    items: Arc<ItemRegistry>,
    recipes: Arc<RecipeRegistry>,
    memory: Option<CrafterMemory>,
    options: Rc<Vec<RecipeOption>>,
    /// 本帧玩家点出来的指令。
    pub(super) cmd: Option<ContainerOp>,
}

fn counted(items: &ItemRegistry, stacks: &[(ItemId, u32)]) -> String {
    let one = |&(id, n): &(ItemId, u32)| format!("{}×{n}", item_def_name(items.get(id)));
    stacks.iter().map(one).collect::<Vec<_>>().join(" ")
}

fn option(items: &ItemRegistry, id: u32, recipe: &Recipe) -> RecipeOption {
    let inputs: Vec<_> = recipe
        .ingredients()
        .iter()
        .map(|s| (s.item, s.count))
        .collect();
    let outputs = vec![(recipe.output.item, recipe.output.count)];
    RecipeOption {
        id,
        label: item_def_name(items.get(recipe.output.item)),
        tip: format!("{} → {}", counted(items, &inputs), counted(items, &outputs)),
        inputs,
        outputs,
        fluid_inputs: Vec::new(),
        fluid_outputs: Vec::new(),
    }
}

/// 合成器做得了的全部配方，编号是配方表里的序号。
pub(super) fn options(game: &VoxelGame) -> Vec<RecipeOption> {
    let (items, recipes) = game.shared_catalog();
    let all = recipes.all().iter().enumerate();
    all.filter(|(_, r)| r.fits_grid(3))
        .map(|(i, r)| option(&items, i as u32, r))
        .collect()
}

fn op(kind: u8, count: u32) -> ContainerOp {
    ContainerOp {
        kind,
        slot: 0,
        count,
    }
}

impl Panel {
    pub(super) fn new(
        game: &VoxelGame,
        memory: Option<CrafterMemory>,
        options: Rc<Vec<RecipeOption>>,
    ) -> Self {
        let (items, recipes) = game.shared_catalog();
        Self {
            items,
            recipes,
            memory,
            options,
            cmd: None,
        }
    }

    /// 第 `slot` 格记着要放的物品。
    pub(super) fn ghost(&self, slot: usize) -> Option<ItemId> {
        let key = self.memory.as_ref()?.cells.get(slot)?.as_deref()?;
        self.items.id(key)
    }

    /// Shift 点击只往记着要它的格子里放。
    pub(super) fn takes(&self, slot: usize, item: ItemId) -> bool {
        self.memory.is_none() || self.ghost(slot) == Some(item)
    }

    pub(super) fn status(&self, slots: &Inventory) -> (String, Tone) {
        let Some(memory) = &self.memory else {
            return (tr("ui.crafter.pick_first"), Tone::Blocked);
        };
        let held: Vec<Option<ItemStack>> = (0..slots.len()).map(|i| slots.get(i)).collect();
        let stray = held.iter().take(OUTPUT).enumerate();
        let stray = stray
            .into_iter()
            .any(|(i, s)| s.is_some_and(|s| !memory.wants(i, &s, &self.items)));
        if stray {
            return (tr("ui.crafter.stray"), Tone::Blocked);
        }
        let made = self.recipes.get(&memory.recipe).map(|r| r.output);
        let full = made
            .zip(held.get(OUTPUT).copied().flatten())
            .is_some_and(|(made, s)| {
                !s.same_kind(&made) || s.count + made.count > self.items.max_stack(made.item)
            });
        if full {
            return (tr("ui.crafter.full"), Tone::Blocked);
        }
        let missing: Vec<(ItemId, u32)> = memory
            .missing(&held, &self.items)
            .into_iter()
            .filter_map(|(key, n)| Some((self.items.id(&key)?, n)))
            .collect();
        if !missing.is_empty() {
            let list = counted(&self.items, &missing);
            return (tr("ui.crafter.missing").replace("{}", &list), Tone::Blocked);
        }
        let key = match memory.pulse {
            true => "ui.crafter.waiting_signal",
            false => "ui.crafter.running",
        };
        (tr(key), Tone::Running)
    }

    pub(super) fn pick(&self) -> RecipePick {
        let id = self.memory.as_ref().map(|m| m.recipe.as_str());
        let at = id.and_then(|id| self.recipes.all().iter().position(|r| r.id == id));
        RecipePick {
            options: self.options.as_ref().clone(),
            current: at.map(|i| i as u32),
            must_pick: true,
        }
    }

    pub(super) fn choose(&mut self, choice: Option<u32>) {
        let count = choice.map_or(0, |i| i + 1);
        self.cmd = Some(op(recipe_memory::SET, count));
    }

    pub(super) fn buttons(&self) -> Vec<String> {
        let mut out = vec![tr("ui.crafter.record")];
        if let Some(memory) = &self.memory {
            out.push(tr(match memory.pulse {
                true => "ui.crafter.mode_signal",
                false => "ui.crafter.mode_auto",
            }));
            out.push(tr("ui.crafter.clear"));
        }
        out
    }

    pub(super) fn press(&mut self, index: usize) {
        let pulse = self.memory.as_ref().is_some_and(|m| m.pulse);
        self.cmd = match index {
            0 => Some(op(recipe_memory::RECORD, 1)),
            1 => Some(op(recipe_memory::PULSE, u32::from(!pulse))),
            2 => Some(op(recipe_memory::SET, 0)),
            _ => None,
        };
    }
}
