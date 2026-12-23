//! 生产流程图的数据：从目标物品或液体反推全部工序，同一种东西只出现一次。
//! 只读配方表，不改背包；排版和绘制由界面层做。

mod graph;

use std::collections::HashMap;

pub use graph::{Edge, Graph, Node};

use crate::recipe::{Kind, RecipeRegistry};
use crate::stations::FluidRecipe;
use crate::{ItemId, ItemRegistry};

/// 流程里流动的东西。物品按件计，液体按毫升计。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Res {
    /// 物品，按物品编号指代。
    Item(ItemId),
    /// 液体，按液体标识指代。
    Fluid(String),
}

/// 某种东西的一种做法。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Way {
    /// 稳定配方标识；流体或无独立标识的特殊工位配方为 `None`。
    pub recipe_id: Option<String>,
    /// 配方站标识；手搓和工作台照原样给出。
    pub station: String,
    /// 每做一次的投入：（资源编号，数量）。
    pub inputs: Vec<(usize, u64)>,
    /// 每做一次得到多少。
    pub out: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct WayMeta {
    pub time_ms: u32,
    pub energy: u32,
    pub byproducts: Vec<(usize, u64)>,
}

/// 全部资源和做法的索引，建一次后反复出图。
#[derive(Debug, Default)]
pub struct FlowBook {
    res: Vec<Res>,
    keys: Vec<String>,
    ids: HashMap<Res, usize>,
    by_key: HashMap<String, usize>,
    ways: Vec<Vec<Way>>,
    meta: Vec<Vec<WayMeta>>,
    default: Vec<Option<usize>>,
}

impl FlowBook {
    /// 由物品表、配方表和流体配方建立索引，建一次即可反复出图。
    pub fn new(items: &ItemRegistry, recipes: &RecipeRegistry, fluids: &[FluidRecipe]) -> Self {
        let mut book = Self::default();
        for r in recipes.all() {
            let inputs = r
                .ingredients()
                .iter()
                .map(|s| (book.intern(items, Res::Item(s.item)), u64::from(s.count)))
                .collect();
            let at = book.intern(items, Res::Item(r.output.item));
            let (time_ms, energy) = match &r.kind {
                Kind::Process {
                    time_ms, energy, ..
                } => (*time_ms, *energy),
                _ => (0, 0),
            };
            let way = Way {
                recipe_id: Some(r.id.clone()),
                station: r.station.clone(),
                inputs,
                out: u64::from(r.output.count.max(1)),
            };
            book.push_way(
                at,
                way,
                WayMeta {
                    time_ms,
                    energy,
                    byproducts: Vec::new(),
                },
            );
        }
        fluids.iter().for_each(|f| book.add_fluid(items, f));
        book.pick_defaults();
        book
    }

    pub(crate) fn push_way(&mut self, at: usize, way: Way, meta: WayMeta) {
        self.ways[at].push(way);
        self.meta[at].push(meta);
    }

    pub(crate) fn intern(&mut self, items: &ItemRegistry, res: Res) -> usize {
        if let Some(&i) = self.ids.get(&res) {
            return i;
        }
        let i = self.res.len();
        let key = match &res {
            Res::Item(id) => items.get(*id).key.clone(),
            Res::Fluid(k) => format!("fluid:{k}"),
        };
        self.ids.insert(res.clone(), i);
        self.by_key.insert(key.clone(), i);
        self.res.push(res);
        self.keys.push(key);
        self.ways.push(Vec::new());
        self.meta.push(Vec::new());
        i
    }

    fn unpacks(&self, of: usize, way: &Way) -> bool {
        let [(from, _)] = way.inputs[..] else {
            return false;
        };
        way.out > 1
            && self.ways[from]
                .iter()
                .any(|w| matches!(w.inputs[..], [(i, _)] if i == of))
    }

    fn pick_defaults(&mut self) {
        let n = self.res.len();
        let mut depth: Vec<u32> = (0..n)
            .map(|i| if self.ways[i].is_empty() { 0 } else { u32::MAX })
            .collect();
        let mut pick = vec![None; n];
        loop {
            self.relax(&mut depth, &mut pick);
            let stuck = |i: &usize| depth[*i] == u32::MAX;
            let simple = |i: &usize| self.ways[*i].iter().all(|w| w.inputs.len() == 1);
            match (0..n)
                .filter(stuck)
                .find(simple)
                .or_else(|| (0..n).find(stuck))
            {
                Some(i) => depth[i] = 0,
                None => break,
            }
        }
        self.default = pick;
    }

    fn relax(&self, depth: &mut [u32], pick: &mut [Option<usize>]) {
        let mut changed = true;
        while changed {
            changed = false;
            for i in 0..depth.len() {
                for (w, way) in self.ways[i].iter().enumerate() {
                    if self.unpacks(i, way) {
                        continue;
                    }
                    let d = way
                        .inputs
                        .iter()
                        .map(|&(k, _)| depth[k])
                        .max()
                        .unwrap_or(0)
                        .saturating_add(1);
                    if d < depth[i] {
                        (depth[i], pick[i], changed) = (d, Some(w), true);
                    }
                }
            }
        }
    }

    /// 资源的编号；不在索引中时为 None。
    pub fn id(&self, res: &Res) -> Option<usize> {
        self.ids.get(res).copied()
    }

    /// 按稳定键查找资源编号（物品为物品键，液体为 `fluid:<key>`）。
    pub fn id_by_key(&self, key: &str) -> Option<usize> {
        self.by_key
            .get(key)
            .or_else(|| self.by_key.get(&format!("fluid:{key}")))
            .copied()
    }

    /// 编号对应的资源，编号越界会 panic。
    pub fn res(&self, id: usize) -> &Res {
        &self.res[id]
    }

    /// 编号对应的稳定字符串键（物品为物品键，液体为 `fluid:<key>`）。
    pub fn res_key(&self, id: usize) -> &str {
        &self.keys[id]
    }

    /// 资源的全部做法，按登记顺序。
    pub fn ways(&self, id: usize) -> &[Way] {
        &self.ways[id]
    }

    /// 指定做法是否为拆包互换配方。
    pub fn is_unpack(&self, id: usize, way: usize) -> bool {
        self.ways
            .get(id)
            .and_then(|l| l.get(way))
            .is_some_and(|w| self.unpacks(id, w))
    }

    pub(crate) fn way_meta(&self, id: usize, way: usize) -> &WayMeta {
        &self.meta[id][way]
    }

    /// 默认做法的下标；None 表示直接备料。
    pub fn default_way(&self, id: usize) -> Option<usize> {
        self.default[id]
    }

    /// 换到下一种做法；最后一种之后是“直接备料”。
    pub fn next_way(&self, id: usize, now: Option<usize>) -> Option<usize> {
        let next = now.map_or(0, |w| w + 1);
        (next < self.ways[id].len()).then_some(next)
    }
}
