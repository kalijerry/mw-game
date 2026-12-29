use crate::inventory::Inventory;
use crate::item::{ItemRegistry, ItemStack};
use crate::recipe::{Kind, Recipe, RecipeRegistry};

/// 合成格。随身是 2×2，工作台是 3×3。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    /// 列数。
    pub w: usize,
    /// 行数。
    pub h: usize,
    /// 格子内容，行优先，共 w×h 格。
    pub cells: Inventory,
}

impl Grid {
    /// 创建 w×h 的空合成格。
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            cells: Inventory::new(w * h),
        }
    }

    /// 非空格的外包围盒内的物品，按行优先排列。
    fn trimmed(&self) -> Option<(usize, usize, Vec<Option<crate::ItemId>>)> {
        let filled: Vec<(usize, usize)> = (0..self.cells.len())
            .filter(|&i| self.cells.get(i).is_some())
            .map(|i| (i % self.w, i / self.w))
            .collect();
        let (x0, x1) = (
            filled.iter().map(|p| p.0).min()?,
            filled.iter().map(|p| p.0).max()?,
        );
        let (y0, y1) = (
            filled.iter().map(|p| p.1).min()?,
            filled.iter().map(|p| p.1).max()?,
        );
        let mut out = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                out.push(self.cells.get(y * self.w + x).map(|s| s.item));
            }
        }
        Some((x1 - x0 + 1, y1 - y0 + 1, out))
    }

    /// 把格子里同一种物品平均分到所有已有物品的格子里，余数给靠前的格子。
    /// 摆了不同物品、或不足两格时不动。
    pub fn spread(&mut self) {
        let cells: Vec<usize> = (0..self.cells.len())
            .filter(|&i| self.cells.get(i).is_some())
            .collect();
        let Some(first) = cells.first().and_then(|&i| self.cells.get(i)) else {
            return;
        };
        let same = cells
            .iter()
            .all(|&i| self.cells.get(i).is_some_and(|s| s.item == first.item));
        if cells.len() < 2 || !same {
            return;
        }
        let total: u32 = cells
            .iter()
            .filter_map(|&i| self.cells.get(i))
            .map(|s| s.count)
            .sum();
        let n = cells.len() as u32;
        for (k, &i) in cells.iter().enumerate() {
            if let Some(mut s) = self.cells.get(i) {
                s.count = total / n + u32::from((k as u32) < total % n);
                self.cells.set(i, Some(s));
            }
        }
    }

    /// 当前摆放能做出什么。同时匹配时取注册顺序靠前的配方。
    /// 随身格与工作台都匹配 `hand` 和 `workbench` 配方，摆得下就能做。
    pub fn find<'a>(&self, recipes: &'a RecipeRegistry) -> Option<&'a Recipe> {
        let (w, h, cells) = self.trimmed()?;
        recipes.all().iter().find(|r| {
            r.on_grid_station()
                && match &r.kind {
                    Kind::Shaped {
                        w: rw,
                        h: rh,
                        cells: rc,
                    } => *rw == w && *rh == h && (*rc == cells || *rc == mirror(w, &cells)),
                    Kind::Shapeless(list) => {
                        let mut want = list.clone();
                        let have: Vec<_> = cells.iter().flatten().copied().collect();
                        have.len() == want.len()
                            && have.iter().all(|i| {
                                want.iter()
                                    .position(|x| x == i)
                                    .map(|p| want.swap_remove(p))
                                    .is_some()
                            })
                    }
                    Kind::Process { .. } => false,
                }
        })
    }

    /// 当前摆放能做出的成品，不消耗材料；做不出时为 None。
    pub fn preview(&self, recipes: &RecipeRegistry) -> Option<ItemStack> {
        self.find(recipes).map(|r| r.output)
    }

    /// 合成格双件同种损毁工具合修：恰有两件相同且仅含耐久数据的损毁工具时，
    /// 合并剩余耐久并给予 +5% 最大耐久加成（封顶于最大耐久）。
    pub fn repair_result(&self, reg: &ItemRegistry) -> Option<ItemStack> {
        let mut non_empty = (0..self.cells.len()).filter_map(|i| self.cells.get(i));
        let a = non_empty.next()?;
        let b = non_empty.next()?;
        if non_empty.next().is_some() || a.item != b.item || a.count != 1 || b.count != 1 {
            return None;
        }
        if !only_wear_data(reg, a) || !only_wear_data(reg, b) {
            return None;
        }
        let (da, max_a) = reg.tool_durability(a)?;
        let (db, max_b) = reg.tool_durability(b)?;
        let max = max_a.min(max_b);
        if max == 0 || (da >= max && db >= max) {
            return None;
        }
        let bonus = (u64::from(max) * 5 / 100) as u32;
        let new_dur = da.saturating_add(db).saturating_add(bonus).min(max);
        let new_wear = max.saturating_sub(new_dur);
        let out = ItemStack::new(a.item, 1);
        Some(reg.with_entry(
            out,
            crate::tool::TOOL_WEAR_KEY,
            (new_wear > 0).then(|| new_wear.to_le_bytes().to_vec()),
        ))
    }

    /// 当前摆放能做出的成品（优先匹配配方，否则尝试双件工具合修）。
    pub fn preview_with(&self, reg: &ItemRegistry, recipes: &RecipeRegistry) -> Option<ItemStack> {
        self.preview(recipes).or_else(|| self.repair_result(reg))
    }

    /// 取走一份成品：配方匹配时每个非空格减一件（合成手具改为扣耐久），
    /// 否则执行双件工具合修并消耗两件源工具。
    pub fn craft_once(
        &mut self,
        reg: &ItemRegistry,
        recipes: &RecipeRegistry,
    ) -> Option<ItemStack> {
        if let Some(out) = self.find(recipes).map(|r| r.output) {
            for i in 0..self.cells.len() {
                if let Some(s) = self.cells.get(i) {
                    self.cells.set(i, reg.after_craft(s));
                }
            }
            return Some(out);
        }
        let out = self.repair_result(reg)?;
        for i in 0..self.cells.len() {
            if self.cells.get(i).is_some() {
                self.cells.set(i, None);
            }
        }
        Some(out)
    }

    /// Shift 点成品：反复制作直到背包放不下或材料用完，返回制作次数。
    pub fn craft_all_into(
        &mut self,
        reg: &ItemRegistry,
        recipes: &RecipeRegistry,
        inv: &mut Inventory,
    ) -> u32 {
        let mut n = 0;
        while let Some(out) = self.preview_with(reg, recipes) {
            if n >= 64 || !inv.can_fit(reg, out) {
                break;
            }
            self.craft_once(reg, recipes);
            inv.insert(reg, out);
            n += 1;
        }
        n
    }
}

fn only_wear_data(reg: &ItemRegistry, stack: ItemStack) -> bool {
    stack.data.is_none_or(|id| {
        reg.item_data(id)
            .keys()
            .all(|k| k == crate::tool::TOOL_WEAR_KEY)
    })
}

fn mirror(w: usize, cells: &[Option<crate::ItemId>]) -> Vec<Option<crate::ItemId>> {
    cells
        .chunks(w)
        .flat_map(|row| row.iter().rev().copied())
        .collect()
}
