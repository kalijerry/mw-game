//! 合成器记住的配方与空槽位禁用掩码。漏斗、管线、界面和合成都只认这份记录。

use crate::crafter::{CRAFTER_OUTPUT, CRAFTER_SLOTS};
use mw_items::{Grid, ItemRegistry, ItemStack, Recipe, RecipeRegistry};

/// 合成格格数。
pub const GRID_CELLS: usize = CRAFTER_OUTPUT;

/// 合成格全开掩码（低 9 位）。
pub const GRID_MASK: u16 = (1u16 << GRID_CELLS) - 1;

/// 合成器记住的配方与禁用空槽位掩码。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Memory {
    /// 配方标识；为空串时表示自由模式（仅靠槽位禁用开关与当前摆法自动匹配配方）。
    pub recipe: String,
    /// 九个合成格各放哪种物品（物品名），不用的格为 `None`。
    pub cells: [Option<String>; GRID_CELLS],
    /// 为真时收到一次信号做一份；为假时料齐就做，有信号时停下。
    pub pulse: bool,
    /// 已禁用的空合成格位掩码（第 `i` 位对应槽位 `i`，`i < 9`）。
    pub disabled: u16,
}

impl Memory {
    /// 无配方的空记录（用于仅禁用部分空槽位的自由模式）。
    pub fn empty() -> Self {
        Self {
            recipe: String::new(),
            cells: Default::default(),
            pulse: false,
            disabled: 0,
        }
    }

    /// 按配方本身的摆法记下；配方摆不进 3×3 时返回 `None`。
    pub fn of(recipe: &Recipe, items: &ItemRegistry) -> Option<Self> {
        let mut cells: [Option<String>; GRID_CELLS] = Default::default();
        for (i, item) in mw_items::fill_plan::recipe_layout(recipe, 3)? {
            cells[i] = Some(items.get(item).key.clone());
        }
        Some(Self {
            recipe: recipe.id.clone(),
            cells,
            pulse: false,
            disabled: 0,
        })
    }

    /// 按合成格里现在的摆法记下；摆法不成配方时返回 `None`。
    pub fn record(
        slots: &[Option<ItemStack>],
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
    ) -> Option<Self> {
        if slots.len() != CRAFTER_SLOTS {
            return None;
        }
        let mut grid = Grid::new(3, 3);
        for (i, s) in slots.iter().take(GRID_CELLS).enumerate() {
            grid.cells.set(i, *s);
        }
        let recipe = grid.find(recipes)?.id.clone();
        let cells = std::array::from_fn(|i| slots[i].map(|s| items.get(s.item).key.clone()));
        Some(Self {
            recipe,
            cells,
            pulse: false,
            disabled: 0,
        })
    }

    /// 是否处于未指定固定配方的自由模式（按禁用槽位与实时摆法合成）。
    pub fn is_free_mode(&self) -> bool {
        self.recipe.is_empty()
    }

    /// 第 `i` 格是否已被禁用。
    pub fn is_disabled(&self, i: usize) -> bool {
        i < GRID_CELLS && (self.disabled & (1u16 << i)) != 0
    }

    /// 切换第 `i` 格的禁用状态，返回切换后的禁用状态；越界返回 `false`。
    pub fn toggle_disabled(&mut self, i: usize) -> bool {
        if i >= GRID_CELLS {
            return false;
        }
        let bit = 1u16 << i;
        self.disabled ^= bit;
        self.disabled & bit != 0
    }

    /// 第 `i` 格要不要这一件。已禁用的格一律拒收；带附加数据的物品只收合成手具。
    pub fn wants(&self, i: usize, stack: &ItemStack, items: &ItemRegistry) -> bool {
        if self.is_disabled(i) {
            return false;
        }
        let usable = stack.data.is_none() || items.is_grid_tool(stack.item);
        let cell = self.cells.get(i).and_then(Option::as_deref);
        usable && cell == Some(items.get(stack.item).key.as_str())
    }

    /// 合成格里还缺哪些物品：每种空着几格，按格的先后。自由模式返回空列表。
    pub fn missing(&self, slots: &[Option<ItemStack>], items: &ItemRegistry) -> Vec<(String, u32)> {
        if self.is_free_mode() {
            return Vec::new();
        }
        let mut out: Vec<(String, u32)> = Vec::new();
        for (i, key) in self.cells.iter().enumerate() {
            let Some(key) = key else { continue };
            let held = slots.get(i).copied().flatten();
            if held.is_some_and(|s| self.wants(i, &s, items)) {
                continue;
            }
            match out.iter_mut().find(|m| &m.0 == key) {
                Some(m) => m.1 += 1,
                None => out.push((key.clone(), 1)),
            }
        }
        out
    }
}

/// 自动搬运能把这件放进哪一格：要它的合成格里现有最少的那个。没记配方时哪都不放。
/// 自由模式下按未禁用槽位先补同种再填空格，并均衡分配到件数最少的槽位。
/// 返回格号和该格现有件数。
pub fn crafter_room(
    memory: Option<&Memory>,
    slots: &[Option<ItemStack>],
    stack: &ItemStack,
    items: &ItemRegistry,
) -> Option<(usize, u32)> {
    let memory = memory?;
    let cap = items.max_stack(stack.item);
    let grid = slots.iter().take(GRID_CELLS).enumerate();
    if memory.is_free_mode() {
        return grid
            .filter(|&(i, _)| !memory.is_disabled(i))
            .filter_map(|(i, s)| match s {
                None => Some((i, 0)),
                Some(s) => (s.same_kind(stack) && s.count < cap).then_some((i, s.count)),
            })
            .min_by_key(|&(i, n)| (n, i));
    }
    grid.filter(|&(i, _)| memory.wants(i, stack, items))
        .filter_map(|(i, s)| match s {
            None => Some((i, 0)),
            Some(s) => (s.same_kind(stack) && s.count < cap).then_some((i, s.count)),
        })
        .min_by_key(|&(i, n)| (n, i))
}

/// 自动搬运能不能从第 `i` 格取走：成品格总能取；记了固定配方以后，放错的料也能取走。
pub fn crafter_gives(
    memory: Option<&Memory>,
    slots: &[Option<ItemStack>],
    i: usize,
    items: &ItemRegistry,
) -> bool {
    let Some(Some(stack)) = slots.get(i) else {
        return false;
    };
    i == CRAFTER_OUTPUT || memory.is_some_and(|m| !m.is_free_mode() && !m.wants(i, stack, items))
}
