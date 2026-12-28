//! 配方与按物品反查的索引。

use std::collections::HashMap;

use crate::item::{DataError, ItemId, ItemRegistry, ItemStack};
use crate::recipe_data;

#[derive(Clone, Debug, PartialEq, Eq)]
/// 配方形式：有序或无序合成，或设备加工。
pub enum Kind {
    /// 有序合成：按形状摆放，允许左右镜像。
    Shaped {
        /// 有序合成的列数。
        w: usize,
        /// 有序合成的行数。
        h: usize,
        /// 按行优先排列的形状，None 为空格。
        cells: Vec<Option<ItemId>>,
    },
    /// 无序合成：每个非空格算一件配料。
    Shapeless(Vec<ItemId>),
    /// 设备加工：输入数量、耗时（游戏毫秒）和能量。
    Process {
        /// 加工的输入物品及数量。
        inputs: Vec<ItemStack>,
        /// 加工耗时，单位为游戏毫秒。
        time_ms: u32,
        /// 加工能量，数值由配方表给出。
        energy: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// 一条配方：制作地点、形式与成品。
pub struct Recipe {
    /// 配方标识，在配方表内唯一。
    pub id: String,
    /// 制作地点：`hand`、`workbench` 或设备标识。前两者都是合成格配方，
    /// 能不能在随身 2×2 做只看摆法大小，见 [`Recipe::fits_grid`]。
    pub station: String,
    /// 配方形式与输入。
    pub kind: Kind,
    /// 成品及件数。
    pub output: ItemStack,
}

impl Recipe {
    /// 各配料合计所需数量，按物品编号排序。
    pub fn ingredients(&self) -> Vec<ItemStack> {
        let mut out: Vec<ItemStack> = Vec::new();
        let mut add = |item: ItemId, n: u32| match out.iter_mut().find(|s| s.item == item) {
            Some(s) => s.count += n,
            None => out.push(ItemStack::new(item, n)),
        };
        match &self.kind {
            Kind::Shaped { cells, .. } => cells.iter().flatten().for_each(|&i| add(i, 1)),
            Kind::Shapeless(items) => items.iter().for_each(|&i| add(i, 1)),
            Kind::Process { inputs, .. } => inputs.iter().for_each(|s| add(s.item, s.count)),
        }
        out.sort_by_key(|s| s.item);
        out
    }

    /// 是否为合成格配方；设备加工返回 false。
    pub fn is_grid(&self) -> bool {
        !matches!(self.kind, Kind::Process { .. })
    }

    /// 是否归合成格做（制作地点为 `hand` 或 `workbench`），不管摆法多大。
    pub fn on_grid_station(&self) -> bool {
        self.is_grid() && (self.station == "hand" || self.station == "workbench")
    }

    /// 能否在边长 `dim` 的合成格里摆下：随身传 2，工作台传 3。
    pub fn fits_grid(&self, dim: usize) -> bool {
        self.on_grid_station()
            && match &self.kind {
                Kind::Shaped { w, h, .. } => *w <= dim && *h <= dim,
                Kind::Shapeless(items) => items.len() <= dim * dim,
                Kind::Process { .. } => false,
            }
    }
}

#[derive(Debug, Default)]
/// 配方表及按成品、配料、制作地点反查的索引。
pub struct RecipeRegistry {
    recipes: Vec<Recipe>,
    by_id: HashMap<String, usize>,
    made: HashMap<ItemId, Vec<usize>>,
    used: HashMap<ItemId, Vec<usize>>,
    stations: HashMap<String, Vec<usize>>,
    extras: HashMap<String, Vec<ItemStack>>,
}

impl RecipeRegistry {
    /// 解析配方表并逐条登记；标识重复时报错。
    pub fn from_json(items: &ItemRegistry, text: &str) -> Result<Self, DataError> {
        let mut reg = Self::default();
        for (recipe, extra) in recipe_data::parse_with_extras(items, text)? {
            reg.add_with_extras(recipe, extra)?;
        }
        Ok(reg)
    }

    /// 登记一条配方。重复标识不会改写已有配方和索引。
    pub fn add(&mut self, recipe: Recipe) -> Result<(), DataError> {
        let index = self.recipes.len();
        if self.by_id.contains_key(&recipe.id) {
            return Err(DataError(format!("配方标识重复：{}", recipe.id)));
        }
        self.by_id.insert(recipe.id.clone(), index);
        self.made.entry(recipe.output.item).or_default().push(index);
        for s in recipe.ingredients() {
            self.used.entry(s.item).or_default().push(index);
        }
        match self.stations.get_mut(&recipe.station) {
            Some(list) => list.push(index),
            None => {
                self.stations.insert(recipe.station.clone(), vec![index]);
            }
        }
        self.recipes.push(recipe);
        Ok(())
    }

    /// 登记一条带固定副产物的配方。
    pub fn add_with_extras(
        &mut self,
        recipe: Recipe,
        extra: Vec<ItemStack>,
    ) -> Result<(), DataError> {
        let id = recipe.id.clone();
        self.add(recipe)?;
        if !extra.is_empty() {
            self.extras.insert(id, extra);
        }
        Ok(())
    }

    /// 主产物之外固定一起出的东西；没有为空。[`Self::makers`] 只按主产物反查。
    pub fn extras(&self, id: &str) -> &[ItemStack] {
        self.extras.get(id).map_or(&[], Vec::as_slice)
    }

    /// 全部配方，按登记顺序。
    pub fn all(&self) -> &[Recipe] {
        &self.recipes
    }

    /// 按配方标识查找，未知标识为 None。
    pub fn get(&self, id: &str) -> Option<&Recipe> {
        self.by_id.get(id).map(|&i| &self.recipes[i])
    }

    /// 在某个制作地点做的配方，按登记顺序。只看这一处的配方，条数不随其他地点的配方增加。
    pub fn at_station<'a>(&'a self, station: &str) -> impl Iterator<Item = &'a Recipe> {
        let list = self.stations.get(station);
        list.into_iter().flatten().map(|&i| &self.recipes[i])
    }

    /// 能做出该物品的配方。
    pub fn makers(&self, item: ItemId) -> Vec<&Recipe> {
        self.made
            .get(&item)
            .into_iter()
            .flatten()
            .map(|&i| &self.recipes[i])
            .collect()
    }

    /// 以该物品为配料的配方。
    pub fn uses(&self, item: ItemId) -> Vec<&Recipe> {
        self.used
            .get(&item)
            .into_iter()
            .flatten()
            .map(|&i| &self.recipes[i])
            .collect()
    }
}
