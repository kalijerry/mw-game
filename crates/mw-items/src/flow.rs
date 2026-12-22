//! 生产流程图的数据：从目标物品或液体反推全部工序，同一种东西只出现一次。
//! 只读配方表，不改背包；排版和绘制由界面层做。

use std::collections::HashMap;

use crate::recipe::RecipeRegistry;
use crate::stations::FluidRecipe;
use crate::{ItemId, ItemRegistry};

/// 流程里流动的东西。物品按件计，液体按毫升计。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Res {
    Item(ItemId),
    Fluid(String),
}

/// 某种东西的一种做法。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Way {
    /// 配方站标识；手搓和工作台照原样给出。
    pub station: String,
    /// 每做一次的投入：（资源编号，数量）。
    pub inputs: Vec<(usize, u64)>,
    /// 每做一次得到多少。
    pub out: u64,
}

/// 全部资源和做法的索引，建一次后反复出图。
#[derive(Debug, Default)]
pub struct FlowBook {
    res: Vec<Res>,
    ids: HashMap<Res, usize>,
    ways: Vec<Vec<Way>>,
    /// 默认做法；`None` 表示直接备料。
    default: Vec<Option<usize>>,
}

impl FlowBook {
    pub fn new(items: &ItemRegistry, recipes: &RecipeRegistry, fluids: &[FluidRecipe]) -> Self {
        let mut book = Self::default();
        for r in recipes.all() {
            let inputs = r
                .ingredients()
                .iter()
                .map(|s| (book.intern(Res::Item(s.item)), u64::from(s.count)))
                .collect();
            let at = book.intern(Res::Item(r.output.item));
            book.ways[at].push(Way {
                station: r.station.clone(),
                inputs,
                out: u64::from(r.output.count.max(1)),
            });
        }
        for f in fluids {
            book.add_fluid(items, f);
        }
        book.pick_defaults();
        book
    }

    fn add_fluid(&mut self, items: &ItemRegistry, f: &FluidRecipe) {
        let mut inputs = Vec::new();
        for (key, n) in &f.items_in {
            let Some(id) = items.id(key) else { return };
            inputs.push((self.intern(Res::Item(id)), u64::from(*n)));
        }
        for (key, ml) in &f.fluids_in {
            inputs.push((self.intern(Res::Fluid(key.clone())), u64::from(*ml)));
        }
        let solid = f
            .items_out
            .iter()
            .filter_map(|(k, n)| items.id(k).map(|id| (Res::Item(id), *n)));
        let liquid = f
            .fluids_out
            .iter()
            .map(|(k, ml)| (Res::Fluid(k.clone()), *ml));
        for (res, out) in solid.chain(liquid).collect::<Vec<_>>() {
            let at = self.intern(res);
            self.ways[at].push(Way {
                station: f.station.clone(),
                inputs: inputs.clone(),
                out: u64::from(out.max(1)),
            });
        }
    }

    fn intern(&mut self, res: Res) -> usize {
        if let Some(&i) = self.ids.get(&res) {
            return i;
        }
        let i = self.res.len();
        self.ids.insert(res.clone(), i);
        self.res.push(res);
        self.ways.push(Vec::new());
        i
    }

    /// 拆包做法：一种东西拆回好几个，而它本身又只是由这几个压成的。
    /// 默认不走，否则煤和煤块这类互换配方分不出谁是原料。
    fn unpacks(&self, of: usize, way: &Way) -> bool {
        let [(from, _)] = way.inputs[..] else {
            return false;
        };
        way.out > 1
            && self.ways[from]
                .iter()
                .any(|w| matches!(w.inputs[..], [(i, _)] if i == of))
    }

    /// 默认走从原料数起层数最少的做法，这样默认图里不会有环。
    fn pick_defaults(&mut self) {
        let n = self.res.len();
        let mut depth: Vec<u32> = (0..n)
            .map(|i| if self.ways[i].is_empty() { 0 } else { u32::MAX })
            .collect();
        let mut pick = vec![None; n];
        loop {
            let mut changed = false;
            for i in 0..n {
                for (w, way) in self.ways[i].iter().enumerate() {
                    if self.unpacks(i, way) {
                        continue;
                    }
                    let below = way.inputs.iter().map(|&(k, _)| depth[k]).max();
                    let d = below.unwrap_or(0).saturating_add(1);
                    if d < depth[i] {
                        (depth[i], pick[i], changed) = (d, Some(w), true);
                    }
                }
            }
            if !changed {
                break;
            }
        }
        self.default = pick;
    }

    pub fn id(&self, res: &Res) -> Option<usize> {
        self.ids.get(res).copied()
    }

    pub fn res(&self, id: usize) -> &Res {
        &self.res[id]
    }

    pub fn ways(&self, id: usize) -> &[Way] {
        &self.ways[id]
    }

    pub fn default_way(&self, id: usize) -> Option<usize> {
        self.default[id]
    }

    /// 换到下一种做法；最后一种之后是“直接备料”。
    pub fn next_way(&self, id: usize, now: Option<usize>) -> Option<usize> {
        let next = now.map_or(0, |w| w + 1);
        (next < self.ways[id].len()).then_some(next)
    }

    /// 做 `count` 个 `target` 的流程图。`choices` 覆盖默认做法，`stock` 是手头已有数量
    /// （目标本身不抵扣）。
    pub fn graph(
        &self,
        target: usize,
        count: u64,
        choices: &HashMap<usize, Option<usize>>,
        stock: &dyn Fn(&Res) -> u64,
    ) -> Graph {
        let mut walk = Walk {
            book: self,
            choices,
            nodes: Vec::new(),
            at: HashMap::new(),
            done: Vec::new(),
        };
        walk.visit(target);
        let Walk {
            mut nodes, done, ..
        } = walk;
        // 后序反过来就是拓扑序：目标在前，每个节点排在用到它的节点之后。
        let order: Vec<usize> = done.iter().rev().copied().collect();
        nodes[0].need = count;
        for &i in &order {
            let node = &mut nodes[i];
            node.have = stock(&self.res[node.res]);
            let taken = if i == 0 { 0 } else { node.have.min(node.need) };
            let Some(way) = node.way.map(|w| &self.ways[node.res][w]) else {
                continue;
            };
            node.runs = (node.need - taken).div_ceil(way.out);
            let runs = node.runs;
            for e in node.inputs.clone() {
                if !e.back {
                    nodes[e.from].need = nodes[e.from]
                        .need
                        .saturating_add(runs.saturating_mul(e.amount));
                }
            }
        }
        // 按离目标最远到最近编号，图上从左到右号码递增，而且仍是可行的制作顺序。
        let mut far = vec![0u32; nodes.len()];
        for &i in &order {
            for e in nodes[i].inputs.iter().filter(|e| !e.back) {
                far[e.from] = far[e.from].max(far[i] + 1);
            }
        }
        let mut steps: Vec<usize> = done
            .iter()
            .copied()
            .filter(|&i| nodes[i].runs > 0)
            .collect();
        steps.sort_by_key(|&i| std::cmp::Reverse(far[i]));
        for (n, i) in (1..).zip(steps) {
            nodes[i].step = Some(n);
        }
        Graph { nodes, order }
    }
}

/// 节点之间的投料线，从 `from` 节点流向持有它的节点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub from: usize,
    /// 每做一次要多少。
    pub amount: u64,
    /// 回到了自己的下游：配方成环，这一份不再往下展开。
    pub back: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    /// 在 [`FlowBook`] 里的资源编号。
    pub res: usize,
    /// 选中的做法；`None` 是直接备料。
    pub way: Option<usize>,
    pub need: u64,
    pub have: u64,
    /// 要做几次。
    pub runs: u64,
    /// 第几步做；备料和不用做的没有。
    pub step: Option<u32>,
    pub inputs: Vec<Edge>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Graph {
    /// 第一个是目标。
    pub nodes: Vec<Node>,
    /// 拓扑序，目标在前。
    pub order: Vec<usize>,
}

struct Walk<'a> {
    book: &'a FlowBook,
    choices: &'a HashMap<usize, Option<usize>>,
    nodes: Vec<Node>,
    /// 资源编号到（节点，是否已展开完）。
    at: HashMap<usize, (usize, bool)>,
    done: Vec<usize>,
}

impl Walk<'_> {
    fn visit(&mut self, res: usize) -> usize {
        let index = self.nodes.len();
        let way = self
            .choices
            .get(&res)
            .copied()
            .unwrap_or(self.book.default[res])
            .filter(|&w| w < self.book.ways[res].len());
        self.nodes.push(Node {
            res,
            way,
            need: 0,
            have: 0,
            runs: 0,
            step: None,
            inputs: Vec::new(),
        });
        self.at.insert(res, (index, false));
        let inputs = way.map_or(&[][..], |w| &self.book.ways[res][w].inputs[..]);
        for &(input, amount) in inputs {
            let (from, back) = match self.at.get(&input) {
                Some(&(node, finished)) => (node, !finished),
                None => (self.visit(input), false),
            };
            self.nodes[index].inputs.push(Edge { from, amount, back });
        }
        self.at.insert(res, (index, true));
        self.done.push(index);
        index
    }
}
