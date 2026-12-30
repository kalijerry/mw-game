//! 把查询目标整理成页签和当前页的卡片。手搓与工作台合并成一个“合成”页签，
//! 每种设备一个页签，设备的物品配方和流体配方放在一起。

use mw_items::lookup::{availability, how_to_make, used_for, Stock};
use mw_items::{FluidRecipe, ItemId, ItemStack, Kind, Recipe, StationBook};

use super::recovery::{self, Recovery};
use super::sources::{self, is_pseudo, Origin};
use super::{RecipeWindow, Target, PER_PAGE};
use crate::recipe_card::grid_cells;
use crate::Data;

/// 合成页签的内部标识。
pub(crate) const CRAFTING: &str = "crafting";

/// 卡片里的一格。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    Empty,
    Item {
        stack: ItemStack,
        /// 手头不够。
        missing: bool,
    },
    Fluid {
        key: String,
        ml: u32,
    },
}

/// 一张配方卡。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    /// 物品配方的标识；流体配方没有。
    pub recipe: Option<String>,
    /// 合成配方是 3×3 按位置排好；加工配方是依次排列的投入。
    pub inputs: Vec<Cell>,
    pub outputs: Vec<Cell>,
    pub shapeless: bool,
    /// 耗时（游戏毫秒）和整批能量。
    pub process: Option<(u32, u32)>,
    /// 材料是否齐；流体配方不判断。
    pub craftable: Option<bool>,
    /// 材料本身随身不够，但加上附近可用箱子后齐全。
    pub from_nearby: bool,
    /// 比页签写的更高的设备等级要求；没有时为 `None`。
    pub min_tier: Option<u8>,
    /// 配方表之外的来历说明；有它的卡片不是配方。
    pub note: Option<String>,
    /// 来历卡的分布说明，一项一行；有它时不另画 `note`。
    pub details: Vec<String>,
}

/// 当前页。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    /// 页签：配方站标识或合成页签。
    pub categories: Vec<String>,
    pub category: usize,
    pub page: usize,
    pub pages: usize,
    pub cards: Vec<Card>,
    /// 在查一件物品怎么来、却一条也没有。
    pub no_source: bool,
    pub(super) recovery: Option<Recovery>,
}

impl Page {
    pub(crate) fn station(&self) -> &str {
        self.categories
            .get(self.category)
            .map_or("", String::as_str)
    }
}

enum Entry<'a> {
    Items(&'a Recipe),
    Fluid(&'a FluidRecipe),
    Origin(Origin<'a>),
}

impl Entry<'_> {
    fn category(&self) -> &str {
        match self {
            Entry::Items(r) if r.is_grid() => CRAFTING,
            Entry::Items(r) => &r.station,
            Entry::Fluid(f) => &f.station,
            Entry::Origin(o) => o.category,
        }
    }
}

fn entries<'a>(
    target: &Target,
    data: &Data<'a>,
    inv: &dyn Stock,
    book: &'a StationBook,
) -> Vec<Entry<'a>> {
    let fluids = book.fluids().iter();
    match target {
        Target::Item { item, uses } => {
            let found = if *uses {
                used_for(data.recipes, *item, inv)
            } else {
                how_to_make(data.recipes, *item, inv)
            };
            let key = &data.items.get(*item).key;
            let side = |f: &'a FluidRecipe| if *uses { &f.items_in } else { &f.items_out };
            found
                .into_iter()
                .map(|(r, _)| Entry::Items(r))
                .chain(
                    fluids
                        .filter(|f| side(f).iter().any(|(k, _)| k == key))
                        .map(Entry::Fluid),
                )
                .chain(
                    sources::origins(&book.sources, data.items, *item, *uses)
                        .into_iter()
                        .map(Entry::Origin),
                )
                .collect()
        }
        Target::Fluid { key, uses } => fluids
            .filter(|f| {
                let side = if *uses { &f.fluids_in } else { &f.fluids_out };
                side.iter().any(|(k, _)| k == key)
            })
            .map(Entry::Fluid)
            .collect(),
        Target::AllFluids => fluids.map(Entry::Fluid).collect(),
        Target::Station { station } => {
            if station == CRAFTING {
                data.recipes
                    .all()
                    .iter()
                    .filter(|r| r.is_grid())
                    .map(Entry::Items)
                    .collect()
            } else {
                data.recipes
                    .at_station(station)
                    .map(Entry::Items)
                    .chain(fluids.filter(|f| f.station == *station).map(Entry::Fluid))
                    .collect()
            }
        }
    }
}

fn card(
    entry: &Entry,
    data: &Data,
    total: &dyn Stock,
    own: &dyn Stock,
    book: &StationBook,
) -> Card {
    match entry {
        Entry::Items(r) => item_card(r, total, own),
        Entry::Fluid(f) => fluid_card(f, data, book),
        Entry::Origin(o) => sources::card(o, data.items),
    }
}

fn item_card(r: &Recipe, total: &dyn Stock, own: &dyn Stock) -> Card {
    let avail = availability(r, total);
    let from_nearby = avail.craftable && !availability(r, own).craftable;
    let cell = |stack: ItemStack| Cell::Item {
        stack,
        missing: avail.missing.iter().any(|m| m.item == stack.item),
    };
    let (inputs, process) = match (grid_cells(&r.kind), &r.kind) {
        (Some(grid), _) => {
            let one = |c: Option<ItemId>| c.map_or(Cell::Empty, |i| cell(ItemStack::new(i, 1)));
            (grid.into_iter().map(one).collect(), None)
        }
        (
            None,
            Kind::Process {
                inputs,
                time_ms,
                energy,
            },
        ) => (
            inputs.iter().map(|&s| cell(s)).collect(),
            Some((*time_ms, *energy)),
        ),
        (None, _) => (Vec::new(), None),
    };
    let shapeless = matches!(r.kind, Kind::Shapeless(_));
    Card {
        recipe: Some(r.id.clone()),
        inputs,
        outputs: vec![Cell::Item {
            stack: r.output,
            missing: false,
        }],
        shapeless,
        process,
        craftable: Some(avail.craftable),
        from_nearby,
        min_tier: None,
        note: None,
        details: Vec::new(),
    }
}

fn fluid_card(f: &FluidRecipe, data: &Data, book: &StationBook) -> Card {
    let side = |items: &[(String, u32)], fluids: &[(String, u32)]| {
        let items = items.iter().filter_map(|(k, n)| {
            data.items.id(k).map(|id| Cell::Item {
                stack: ItemStack::new(id, *n),
                missing: false,
            })
        });
        let fluids = fluids.iter().map(|(k, ml)| Cell::Fluid {
            key: k.clone(),
            ml: *ml,
        });
        items.chain(fluids).collect::<Vec<_>>()
    };
    Card {
        recipe: None,
        inputs: side(&f.items_in, &f.fluids_in),
        outputs: side(&f.items_out, &f.fluids_out),
        shapeless: false,
        process: Some((f.time_ms, f.energy)),
        craftable: None,
        from_nearby: false,
        min_tier: Some(f.min_tier).filter(|&t| t > book.tier(&f.station).unwrap_or(0)),
        note: None,
        details: Vec::new(),
    }
}

impl RecipeWindow {
    /// 当前页；窗口没开时为 `None`。`data` 的配方表应已按范围过滤。
    pub fn page(&self, data: &Data, inv: &dyn Stock, book: &StationBook) -> Option<Page> {
        self.page_with_stock(data, inv, inv, book)
    }

    /// 同 [`Self::page`]，另传不含附近箱子的 `own` 库存以标注“附近箱子里有”。
    pub(crate) fn page_with_stock(
        &self,
        data: &Data,
        total: &dyn Stock,
        own: &dyn Stock,
        book: &StationBook,
    ) -> Option<Page> {
        let v = self.history.current()?;
        let route = match v.target {
            Target::Item { item, .. } => recovery::trace(data, item, v.recovery),
            _ => None,
        };
        let (recovery, steps) = route.unzip();
        let all: Vec<_> = if v.recovery {
            steps.into_iter().flatten().map(Entry::Items).collect()
        } else {
            entries(&v.target, data, total, book)
        };
        let mut categories: Vec<String> = Vec::new();
        for e in &all {
            if !categories.iter().any(|c| c == e.category()) {
                categories.push(e.category().to_owned());
            }
        }
        // 合成排第一，工位按标识，配方之外的来历排最后。
        if !v.recovery {
            categories.sort_by_key(|c| (is_pseudo(c), c != CRAFTING, c.clone()));
        }
        let category = v.category.min(categories.len().saturating_sub(1));
        let here: Vec<&Entry> = all
            .iter()
            .filter(|e| categories.get(category).is_some_and(|c| c == e.category()))
            .collect();
        let pages = here.len().div_ceil(PER_PAGE);
        let page = v.page.min(pages.saturating_sub(1));
        let cards = here
            .iter()
            .skip(page * PER_PAGE)
            .take(PER_PAGE)
            .map(|e| card(e, data, total, own, book))
            .collect();
        Some(Page {
            recovery,
            no_source: all.is_empty() && matches!(v.target, Target::Item { uses: false, .. }),
            categories,
            category,
            page,
            pages,
            cards,
        })
    }
}
