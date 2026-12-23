//! 查询栏缓存：本地化检索索引、可合成状态与折叠目录格子只在输入变化时重算。

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use mw_items::lookup::search;
use mw_items::search::{
    build_catalog_slots, build_meta_table, filter_and_sort, CatalogSlot, CatalogSort,
    CraftabilityCache, CraftableFilter, ItemSearchMeta, SearchQuery,
};
use mw_items::{Inventory, ItemId, ItemRegistry, RecipeRegistry, StationBook};

use crate::recipe_window::station_name;

type Table = (usize, usize);

fn table(recipes: &RecipeRegistry) -> Table {
    (std::ptr::from_ref(recipes) as usize, recipes.all().len())
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MetaKey {
    items_ptr: usize,
    items_len: usize,
    recipes: Table,
    fluids_len: usize,
    locale: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SlotsKey {
    meta: MetaKey,
    query: String,
    marks: Vec<String>,
    filter: CraftableFilter,
    sort: CatalogSort,
    only_marks: bool,
    expanded: BTreeSet<String>,
    craft_version: u64,
}

type Order = (String, Vec<String>, usize);
type Scoped = (Table, BTreeSet<String>);

#[derive(Debug, Default)]
pub(crate) struct Cache {
    order: RefCell<Option<(Order, Rc<[ItemId]>)>>,
    meta: RefCell<Option<(MetaKey, Rc<[ItemSearchMeta]>)>>,
    craft: RefCell<CraftabilityCache>,
    slots: RefCell<Option<(SlotsKey, Rc<[CatalogSlot]>)>>,
    scoped: RefCell<Option<(Scoped, Rc<RecipeRegistry>)>>,
}

impl Cache {
    /// 兼容旧版调用方的简化搜索结果。
    pub(crate) fn order(&self, reg: &ItemRegistry, query: &str, marks: &[String]) -> Rc<[ItemId]> {
        let mut slot = self.order.borrow_mut();
        if let Some((key, list)) = slot.as_ref() {
            if key.0 == query && key.1 == marks && key.2 == reg.len() {
                return list.clone();
            }
        }
        let mut list = search(reg, query);
        if query.is_empty() {
            let front: Vec<ItemId> = marks.iter().filter_map(|k| reg.id(k)).collect();
            list.retain(|id| !front.contains(id));
            list.splice(0..0, front);
        }
        let list: Rc<[ItemId]> = list.into();
        *slot = Some(((query.to_owned(), marks.to_vec(), reg.len()), list.clone()));
        list
    }

    fn meta_for(
        &self,
        reg: &ItemRegistry,
        recipes: &RecipeRegistry,
        book: &StationBook,
    ) -> (MetaKey, Rc<[ItemSearchMeta]>) {
        let key = MetaKey {
            items_ptr: std::ptr::from_ref(reg) as usize,
            items_len: reg.len(),
            recipes: table(recipes),
            fluids_len: book.fluids().len(),
            locale: crate::i18n::locale().as_str().to_owned(),
        };
        let mut slot = self.meta.borrow_mut();
        if let Some((cached, list)) = slot.as_ref() {
            if *cached == key {
                return (key, list.clone());
            }
        }
        let mut built = build_meta_table(
            reg,
            recipes,
            book.fluids(),
            |id| crate::i18n::item_def_name(reg.get(id)),
            |id| crate::tips::item_lines(reg, id).join("\n"),
        );
        for entry in &mut built {
            let localized: Vec<String> = entry
                .stations
                .iter()
                .map(|st| station_name(reg, st))
                .collect();
            for name in localized {
                if !entry.stations.iter().any(|s| s == &name) {
                    entry.stations.push(name);
                }
            }
        }
        let rc: Rc<[ItemSearchMeta]> = built.into();
        *slot = Some((key.clone(), rc.clone()));
        (key, rc)
    }

    /// 计算或复用经过高级语法、实时可合成筛选、排序与变体折叠后的目录格子列表。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn catalog_slots(
        &self,
        reg: &ItemRegistry,
        recipes: &RecipeRegistry,
        inv: &Inventory,
        book: &StationBook,
        query: &str,
        marks: &[String],
        only_marks: bool,
        filter: CraftableFilter,
        sort: CatalogSort,
        expanded: &BTreeSet<String>,
    ) -> Rc<[CatalogSlot]> {
        let (meta_key, meta) = self.meta_for(reg, recipes, book);
        let need_craft = filter != CraftableFilter::All || sort == CatalogSort::CraftableFirst;
        let craft_version = if need_craft {
            let need_chain =
                filter == CraftableFilter::ChainOnly || sort == CatalogSort::CraftableFirst;
            let mut craft = self.craft.borrow_mut();
            craft.sync(recipes, inv, need_chain);
            craft.version()
        } else {
            0
        };
        let key = SlotsKey {
            meta: meta_key,
            query: query.to_owned(),
            marks: marks.to_vec(),
            filter,
            sort,
            only_marks,
            expanded: expanded.clone(),
            craft_version,
        };
        let mut slot = self.slots.borrow_mut();
        if let Some((cached, list)) = slot.as_ref() {
            if *cached == key {
                return list.clone();
            }
        }
        let parsed = SearchQuery::parse(query);
        let mut craft = self.craft.borrow_mut();
        let mut items = filter_and_sort(
            reg, recipes, inv, &meta, &parsed, filter, sort, marks, &mut craft,
        );
        if only_marks {
            items.retain(|&id| marks.contains(&reg.get(id).key));
        }
        let auto_expand = !parsed.is_empty();
        let built = build_catalog_slots(reg, &items, &BTreeMap::new(), expanded, auto_expand);
        let rc: Rc<[CatalogSlot]> = built.into();
        *slot = Some((key, rc.clone()));
        rc
    }

    /// 返回底层可合成缓存的重算次数（供测试核验未变化时复用）。
    pub(crate) fn craft_recomputes(&self) -> u64 {
        self.craft.borrow().recomputes()
    }

    /// 只留 `stations` 里配方站的配方表；`build` 只在表或范围变了时调用。
    pub(crate) fn scoped(
        &self,
        recipes: &RecipeRegistry,
        stations: &BTreeSet<String>,
        build: impl FnOnce() -> RecipeRegistry,
    ) -> Rc<RecipeRegistry> {
        let key = (table(recipes), stations.clone());
        let mut slot = self.scoped.borrow_mut();
        if let Some((_, r)) = slot.as_ref().filter(|(k, _)| *k == key) {
            return r.clone();
        }
        let built = Rc::new(build());
        *slot = Some((key, built.clone()));
        built
    }
}
