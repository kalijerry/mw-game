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

/// 复制下来的配方：配方表里的序号和是否按信号做。
pub(in crate::voxel_ui) type Clip = (u32, bool);

/// 一帧的合成器状态。
pub(super) struct Panel {
    items: Arc<ItemRegistry>,
    recipes: Arc<RecipeRegistry>,
    memory: Option<CrafterMemory>,
    options: Rc<Vec<RecipeOption>>,
    /// 手上复制着的配方。
    pub(super) clip: Option<Clip>,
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
        clip: Option<Clip>,
    ) -> Self {
        let (items, recipes) = game.shared_catalog();
        Self {
            items,
            recipes,
            memory,
            options,
            clip,
            cmd: None,
        }
    }

    /// 第 `slot` 格记着要放的物品。
    pub(super) fn ghost(&self, slot: usize) -> Option<ItemId> {
        let key = self.memory.as_ref()?.cells.get(slot)?.as_deref()?;
        self.items.id(key)
    }

    /// 第 `slot` 格是否已被禁用。
    pub(super) fn slot_disabled(&self, slot: usize) -> bool {
        slot < OUTPUT && self.memory.as_ref().is_some_and(|m| m.is_disabled(slot))
    }

    /// 禁用槽位拒绝手动放入和自动转移。
    pub(super) fn accepts(&self, slot: usize) -> bool {
        !self.slot_disabled(slot)
    }

    /// Shift 点击：自由模式下放进未禁用格；固定配方只放进记着要它的未禁用格。
    pub(super) fn takes(&self, slot: usize, item: ItemId) -> bool {
        if self.slot_disabled(slot) {
            return false;
        }
        self.memory.as_ref().is_none_or(CrafterMemory::is_free_mode)
            || self.ghost(slot) == Some(item)
    }

    /// 空手右键空合成格时切换禁用状态；成品格、非空槽及固定配方必用槽拒绝切换。
    pub(super) fn toggle_slot(&mut self, slot: usize, slots: &Inventory) -> bool {
        if slot >= OUTPUT || slots.get(slot).is_some() {
            return false;
        }
        if let Some(m) = &self.memory {
            let required = !m.is_free_mode() && m.cells[slot].is_some() && !m.is_disabled(slot);
            if required {
                return false;
            }
        }
        self.cmd = Some(ContainerOp {
            kind: recipe_memory::TOGGLE_SLOT,
            slot: slot as u16,
            count: 0,
        });
        true
    }

    pub(super) fn status(&self, slots: &Inventory) -> (String, Tone) {
        let Some(memory) = &self.memory else {
            return (tr("ui.crafter.pick_first"), Tone::Blocked);
        };
        if memory.is_free_mode() {
            let count = memory.disabled.count_ones().to_string();
            return (
                tr("ui.crafter.disabled_slots").replace("{}", &count),
                Tone::Quiet,
            );
        }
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

    fn index(&self) -> Option<u32> {
        let memory = self.memory.as_ref()?;
        if memory.is_free_mode() {
            return None;
        }
        let id = &memory.recipe;
        let at = self.recipes.all().iter().position(|r| &r.id == id);
        at.map(|i| i as u32)
    }

    pub(super) fn pick(&self) -> RecipePick {
        RecipePick {
            options: self.options.as_ref().clone(),
            current: self.index(),
            must_pick: true,
        }
    }

    pub(super) fn choose(&mut self, choice: Option<u32>) {
        let count = choice.map_or(0, |i| i + 1);
        self.cmd = Some(op(recipe_memory::SET, count));
    }

    /// 记着配方时是复制、改做法、清掉；没记时是照摆法记下，复制过的话还能粘贴。
    pub(super) fn buttons(&self) -> Vec<String> {
        match &self.memory {
            Some(memory) if !memory.is_free_mode() => vec![
                tr("ui.crafter.copy"),
                tr(match memory.pulse {
                    true => "ui.crafter.mode_signal",
                    false => "ui.crafter.mode_auto",
                }),
                tr("ui.crafter.clear"),
            ],
            _ => {
                let paste = self.clip.map(|_| tr("ui.crafter.paste"));
                std::iter::once(tr("ui.crafter.record"))
                    .chain(paste)
                    .collect()
            }
        }
    }

    pub(super) fn press(&mut self, index: usize) {
        let Some(memory) = self.memory.as_ref().filter(|m| !m.is_free_mode()) else {
            self.cmd = match (index, self.clip) {
                (0, _) => Some(op(recipe_memory::RECORD, 1)),
                (1, Some((recipe, pulse))) => {
                    let pulse = if pulse { recipe_memory::PASTE_PULSE } else { 0 };
                    Some(op(recipe_memory::PASTE, (recipe + 1) | pulse))
                }
                _ => None,
            };
            return;
        };
        let pulse = memory.pulse;
        match index {
            0 => self.clip = self.index().map(|i| (i, pulse)),
            1 => self.cmd = Some(op(recipe_memory::PULSE, u32::from(!pulse))),
            2 => self.cmd = Some(op(recipe_memory::SET, 0)),
            _ => {}
        }
    }
}
