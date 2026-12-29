//! 稀疏配方倒排表。任一有物品输入的配方只有首项有货才可能成立。
//! 每个桶按原表顺序构建；跨桶仍选全局序号最小的可用配方。
use super::precision::Precision;
use super::{Content, Machine, Recipe, AUTO_BATCHES};
use mw_machine::MachineView;
use mw_world::BlockId;
use std::collections::{BTreeMap, BTreeSet};

mod alias;
mod rivals;

#[derive(Default, PartialEq, Eq)]
pub(super) struct Choices(BTreeMap<BlockId, Station>, Precision);

#[derive(Clone, Default, PartialEq, Eq)]
struct Station {
    recipes: Vec<Recipe>,
    by_id: BTreeMap<u32, usize>,
    first: BTreeMap<u32, Vec<usize>>,
    no_item: Vec<usize>,
    /// 登记为默认的配方在 `recipes` 里的序号。
    defaults: BTreeSet<usize>,
    /// 同一种首料里有默认配方时，其余配方不参与自动选择（仍可手动选中）。
    shadowed: BTreeSet<usize>,
    /// 研究解锁的配方在 `recipes` 里的序号，没研究完成时当它不存在。
    research: BTreeSet<usize>,
    /// 没指定配方就不开工，见 [`Choices::pick_first`]。
    pick_first: bool,
    /// 配方序号到吃同样料、做别的东西的配方序号。
    rivals: BTreeMap<usize, Vec<usize>>,
    /// 原配方序号到同产物研究配方序号：解锁后自动加工改用后者。
    upgrades: BTreeMap<usize, usize>,
}

impl Choices {
    /// `defaults` 是默认配方的编号：同一种首料有默认配方时，自动只做默认那条。
    /// `manual` 里的配方从不自动做。`research` 里的配方要研究完成才存在。
    pub(crate) fn new(
        tables: [&mut Content; 5],
        defaults: &BTreeSet<u32>,
        manual: &BTreeSet<u32>,
        research: &BTreeSet<u32>,
    ) -> Self {
        let mut choices = Self::default();
        for table in tables {
            for (block, recipes) in table.take_recipes() {
                let station = choices.0.entry(block).or_default();
                for recipe in recipes {
                    let rank = station.recipes.len();
                    if defaults.contains(&recipe.id) {
                        station.defaults.insert(rank);
                    }
                    if manual.contains(&recipe.id) {
                        station.shadowed.insert(rank);
                    }
                    if research.contains(&recipe.id) {
                        station.research.insert(rank);
                    }
                    station.push(recipe);
                }
            }
        }
        for station in choices.0.values_mut() {
            station.shadow();
            station.link_upgrades();
            station.link_rivals(manual);
        }
        choices
    }

    /// 把 `block` 这种工位设成先选配方：不按料自动挑，指定的配方失效时也不退回自动。
    pub(crate) fn pick_first(&mut self, block: BlockId) {
        if let Some(station) = self.0.get_mut(&block) {
            station.pick_first = true;
        }
    }

    /// 带上分级产品表。
    pub(crate) fn graded(mut self, precision: Precision) -> Self {
        self.1 = precision;
        self
    }

    /// 机器所在方块上，以 `item` 为首料时自动加工会选的配方：有默认配方取默认，否则取表里第一条。
    /// `open` 是已研究完成的配方。
    pub(crate) fn default_for(&self, m: &Machine, item: u32, open: &BTreeSet<u32>) -> Option<u32> {
        let station = self.0.get(&m.recipe_block()?)?;
        if station.pick_first {
            return None;
        }
        let rank = *station
            .first
            .get(&item)?
            .iter()
            .find(|&r| !station.shadowed.contains(r) && !station.locked(*r, open))?;
        if station.ambiguous(m, rank, open) {
            return None;
        }
        let rank = station
            .upgrades
            .get(&rank)
            .filter(|&&v| !station.locked(v, open))
            .map_or(rank, |&v| v);
        Some(station.recipes[rank].id)
    }

    pub(crate) fn order(&self, m: &Machine, open: &BTreeSet<u32>) -> Option<(Recipe, u64)> {
        let (recipe, n) = self.0.get(&m.recipe_block()?)?.select(m, open)?;
        Some((self.1.lit(self.1.apply(recipe, m.tier()), m.beam()), n))
    }

    /// 诊断时可考虑的配方：指定的那条可以是任意一条，自动时不含被默认配方盖住的。
    pub(crate) fn candidates<'a>(
        &'a self,
        m: &'a Machine,
        open: &'a BTreeSet<u32>,
    ) -> impl Iterator<Item = &'a Recipe> {
        let pinned = m.recipe_choice();
        m.recipe_block()
            .and_then(|b| self.0.get(&b))
            .into_iter()
            .flat_map(move |s| {
                let wanted = move |rank: usize, r: &Recipe| {
                    let auto =
                        !s.pick_first && !s.shadowed.contains(&rank) && !s.ambiguous(m, rank, open);
                    !s.locked(rank, open) && (pinned == Some(r.id) || auto)
                };
                s.recipes
                    .iter()
                    .enumerate()
                    .filter(move |(rank, r)| wanted(*rank, r))
                    .map(|(_, r)| r)
            })
    }

    /// 有没有哪条配方归这种方块做。
    pub(crate) fn has(&self, block: BlockId) -> bool {
        self.0.get(&block).is_some_and(|s| !s.recipes.is_empty())
    }

    /// 这台机器现在能跑的全部配方，按配方表顺序。
    pub(crate) fn recipes<'a>(
        &'a self,
        m: &Machine,
        open: &'a BTreeSet<u32>,
    ) -> impl Iterator<Item = &'a Recipe> {
        m.recipe_block()
            .and_then(|b| self.0.get(&b))
            .into_iter()
            .flat_map(move |s| {
                s.recipes
                    .iter()
                    .enumerate()
                    .filter(move |(rank, _)| !s.locked(*rank, open))
                    .map(|(_, r)| r)
            })
    }

    /// Whether `id` is one of the recipes the machine's block can run now.
    pub(crate) fn offers(&self, m: &Machine, id: u32, open: &BTreeSet<u32>) -> bool {
        m.recipe_block()
            .and_then(|b| self.0.get(&b))
            .and_then(|s| Some((s, *s.by_id.get(&id)?)))
            .is_some_and(|(s, rank)| !s.locked(rank, open))
    }
}

impl Station {
    fn push(&mut self, recipe: Recipe) {
        let bucket = match recipe.inputs.first() {
            Some(&(id, _)) => self.first.entry(id).or_default(),
            None => &mut self.no_item,
        };
        bucket.push(self.recipes.len());
        self.by_id.entry(recipe.id).or_insert(self.recipes.len());
        self.recipes.push(recipe);
    }

    fn locked(&self, rank: usize, open: &BTreeSet<u32>) -> bool {
        self.research.contains(&rank) && !open.contains(&self.recipes[rank].id)
    }

    fn link_upgrades(&mut self) {
        let made = |r: &Recipe| r.outputs.first().map(|&(item, _)| item);
        for &variant in &self.research {
            let want = made(&self.recipes[variant]);
            for (rank, recipe) in self.recipes.iter().enumerate() {
                if !self.research.contains(&rank) && made(recipe) == want {
                    self.upgrades.insert(rank, variant);
                }
            }
        }
    }

    fn shadow(&mut self) {
        for bucket in self.first.values() {
            if let Some(d) = bucket.iter().find(|r| self.defaults.contains(r)) {
                self.shadowed.extend(
                    bucket
                        .iter()
                        .copied()
                        .filter(|r| r != d && !self.research.contains(r)),
                );
            }
        }
    }

    fn select(&self, m: &Machine, open: &BTreeSet<u32>) -> Option<(Recipe, u64)> {
        // A pinned recipe the block no longer offers falls back to automatic.
        let pinned = m.recipe_choice().and_then(|id| self.by_id.get(&id));
        if let Some(&rank) = pinned.filter(|&&r| !self.locked(r, open)) {
            return self.upgraded(m, rank, open).or_else(|| {
                let n = fit(m, &self.recipes[rank]);
                (n > 0).then(|| (self.recipes[rank].clone(), n))
            });
        }
        if self.pick_first {
            return None;
        }
        let mut best = usize::MAX;
        let mut count = 0;
        let mut consider = |candidates: &[usize]| {
            for &rank in candidates {
                if rank >= best {
                    break;
                }
                if self.shadowed.contains(&rank)
                    || self.locked(rank, open)
                    || self.ambiguous(m, rank, open)
                {
                    continue;
                }
                let n = fit(m, &self.recipes[rank]);
                if n > 0 {
                    best = rank;
                    count = n;
                    break;
                }
            }
        };
        consider(&self.no_item);
        for (item, _) in m.input.stock() {
            if let Some(bucket) = self.first.get(&item) {
                consider(bucket);
            }
        }
        let upgraded = self.upgraded(m, best, open);
        upgraded.or_else(|| self.recipes.get(best).map(|r| (r.clone(), count)))
    }

    /// 原配方有解锁了的研究做法、料也够时改用研究做法。手动指定原配方时也一样。
    fn upgraded(&self, m: &Machine, rank: usize, open: &BTreeSet<u32>) -> Option<(Recipe, u64)> {
        let &variant = self.upgrades.get(&rank)?;
        if self.locked(variant, open) {
            return None;
        }
        let n = fit(m, &self.recipes[variant]);
        (n > 0).then(|| (self.recipes[variant].clone(), n))
    }
}

fn fit(m: &Machine, recipe: &Recipe) -> u64 {
    // 冷热条件不合的做法不参与自动挑选，让位给同料的另一条。
    if !m.suits_climate(recipe.id) {
        return 0;
    }
    let mut n = AUTO_BATCHES.saturating_mul(u64::from(m.bulk()));
    for &(item, k) in &recipe.inputs {
        n = n.min(u64::from(m.input.count(item) / k.max(1)));
        if n == 0 {
            return 0;
        }
    }
    for (i, &(fluid, k)) in recipe.fluids.inputs.iter().enumerate() {
        let Some((id, ml)) = m
            .tanks_in
            .get(i)
            .and_then(|t| t.read().unwrap_or_else(|e| e.into_inner()).contents())
        else {
            return 0;
        };
        if id != fluid {
            return 0;
        }
        n = n.min(u64::from(ml / k.max(1)));
    }
    // 订单取整批数：零头订单会让成批机器隔一批只开半批。不足一批时照实下。
    let bulk = u64::from(m.bulk());
    if n > bulk {
        n -= n % bulk;
    }
    n
}

#[cfg(test)]
mod tests;
