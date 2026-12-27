//! 一座厂房会做什么：把厂里前后道工序合起来，只看从外面进什么料、出什么货、要多久。

use std::collections::{BTreeMap, BTreeSet};

use mw_world::BlockPos;

use crate::Item;

/// 厂里的一道工序。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// 一批投什么料。流体走管道，不归统筹台管，不写在这里。
    pub inputs: Vec<(Item, u64)>,
    /// 一批出什么货。
    pub outputs: Vec<(Item, u64)>,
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
    /// 一批出几件 `item`；不出这种货为 0。
    fn yields(&self, item: Item) -> u64 {
        let mut out = self.outputs.iter();
        out.find(|o| o.0 == item).map_or(0, |o| o.1)
    }
}

impl Floor {
    fn maker(&self, item: Item) -> Option<usize> {
        self.steps.iter().position(|s| s.yields(item) > 0)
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
        self.maker(item)?;
        let mut order = Vec::new();
        self.visit(item, &mut BTreeSet::new(), &mut order);
        let mut need = BTreeMap::from([(item, qty)]);
        let mut batches = vec![0u64; self.steps.len()];
        let mut load = Load::default();
        for (n, &(made, step)) in order.iter().rev().enumerate() {
            let runs = need
                .remove(&made)
                .unwrap_or(0)
                .div_ceil(self.steps[step].yields(made));
            batches[step] += runs;
            for &(input, each) in &self.steps[step].inputs {
                let want = runs.saturating_mul(each);
                let later = order.iter().rev().skip(n + 1).any(|o| o.0 == input);
                let into = if later { &mut need } else { &mut load.inputs };
                *into.entry(input).or_default() += want;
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
    fn visit(&self, item: Item, seen: &mut BTreeSet<Item>, out: &mut Vec<(Item, usize)>) {
        let Some(step) = self.maker(item).filter(|_| seen.insert(item)) else {
            return;
        };
        for &(input, _) in &self.steps[step].inputs {
            self.visit(input, seen, out);
        }
        out.push((item, step));
    }
}
