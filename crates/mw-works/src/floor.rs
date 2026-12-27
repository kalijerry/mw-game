//! 一座厂房会做什么：把厂里前后道工序合起来，只看从外面进什么料、出什么货、要多久。

use std::collections::{BTreeMap, BTreeSet};

use mw_world::BlockPos;

use crate::Item;

/// 流体编号。
pub type Fluid = u32;

/// 前后道工序之间传的东西。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Good {
    Item(Item),
    Fluid(Fluid),
}

/// 厂里的一道工序。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// 一批投什么料。
    pub inputs: Vec<(Item, u64)>,
    /// 一批出什么货。
    pub outputs: Vec<(Item, u64)>,
    /// 一批用多少流体，毫升。厂里别的工序供得上的算进前道，供不上的由玩家接管道，统筹台不管。
    pub fluids_in: Vec<(Fluid, u64)>,
    /// 一批出多少流体，毫升。
    pub fluids_out: Vec<(Fluid, u64)>,
    /// 一批多久，毫秒。
    pub ms: u64,
    /// 有几台设备同时做。
    pub units: u64,
}

/// 接进库网的一座厂房。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Floor {
    /// 厂房终端，也是这座厂的编号。
    pub terminal: BlockPos,
    /// 现在装着的工序。
    pub steps: Vec<Step>,
    /// 有没有设备在干活。
    pub busy: bool,
    /// 停着，而且不是因为缺统筹台能送的料：断电、缺流体、出口堵住、外壳漏了。
    pub stuck: bool,
    /// 挨着进料口的厂务口。
    pub feeds: Vec<BlockPos>,
    /// 挨着出料口的厂务口。
    pub takes: Vec<BlockPos>,
}

/// 做一定数量的货要从外面送什么、最快多久。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Load {
    /// 从厂外送进去的料。
    pub inputs: BTreeMap<Item, u64>,
    /// 最慢那道工序一直不停要做多久，毫秒。
    pub ms: u64,
}

impl Step {
    /// 一批投的固体和流体。
    fn wants(&self) -> impl Iterator<Item = (Good, u64)> + '_ {
        let items = self.inputs.iter().map(|&(i, n)| (Good::Item(i), n));
        items.chain(self.fluids_in.iter().map(|&(f, n)| (Good::Fluid(f), n)))
    }

    /// 一批出多少 `good`；不出这种货为 0。
    fn yields(&self, good: Good) -> u64 {
        let (made, id) = match good {
            Good::Item(id) => (&self.outputs, id),
            Good::Fluid(id) => (&self.fluids_out, id),
        };
        made.iter().find(|o| o.0 == id).map_or(0, |o| o.1)
    }
}

impl Floor {
    fn maker(&self, good: Good) -> Option<usize> {
        self.steps.iter().position(|s| s.yields(good) > 0)
    }

    /// 会运出厂的货：厂里别的工序还要用的留在厂里，不算。
    pub fn products(&self) -> BTreeSet<Item> {
        let used: BTreeSet<Item> = (self.steps.iter())
            .flat_map(|s| s.inputs.iter().map(|i| i.0))
            .collect();
        let made = self.steps.iter().flat_map(|s| s.outputs.iter());
        made.map(|o| o.0).filter(|i| !used.contains(i)).collect()
    }

    /// 做 `qty` 件 `item` 的料和时间；这座厂不出这种货为 `None`。
    /// 厂里自己接得上的中间料不算进送料。工序绕成圈时，回头的那种料当外来料。
    pub fn load(&self, item: Item, qty: u64) -> Option<Load> {
        let goal = Good::Item(item);
        self.maker(goal)?;
        let mut order = Vec::new();
        self.visit(goal, &mut BTreeSet::new(), &mut order);
        let mut need = BTreeMap::from([(goal, qty)]);
        let mut batches = vec![0u64; self.steps.len()];
        let mut load = Load::default();
        for (n, &(made, step)) in order.iter().rev().enumerate() {
            let runs = need
                .remove(&made)
                .unwrap_or(0)
                .div_ceil(self.steps[step].yields(made));
            batches[step] += runs;
            for (input, each) in self.steps[step].wants() {
                let want = runs.saturating_mul(each);
                let later = order.iter().rev().skip(n + 1).any(|o| o.0 == input);
                match input {
                    _ if later => *need.entry(input).or_default() += want,
                    Good::Item(raw) => *load.inputs.entry(raw).or_default() += want,
                    Good::Fluid(_) => {}
                }
            }
        }
        load.inputs.retain(|_, n| *n > 0);
        let slowest = |(step, runs): (&Step, &u64)| (runs * step.ms).div_ceil(step.units.max(1));
        load.ms = (self.steps.iter().zip(&batches))
            .map(slowest)
            .max()
            .unwrap_or(0);
        Some(load)
    }

    /// 深度优先排出厂内工序的先后，成品排在最后。
    fn visit(&self, good: Good, seen: &mut BTreeSet<Good>, out: &mut Vec<(Good, usize)>) {
        let Some(step) = self.maker(good).filter(|_| seen.insert(good)) else {
            return;
        };
        for (input, _) in self.steps[step].wants() {
            self.visit(input, seen, out);
        }
        out.push((good, step));
    }
}
