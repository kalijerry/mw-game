//! 拆单：从总单要的货往回推，每种货分给会做它的各座厂，快的多分、慢的少分，好一起做完。

use std::collections::{BTreeMap, BTreeSet};

use crate::{Floor, Item};

/// 一座厂分到的一份。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    /// 哪座厂，[`split`] 收到的名单里的下标。
    pub floor: usize,
    /// 做什么。
    pub item: Item,
    /// 做几件。
    pub qty: u64,
    /// 料不断的话要多久，毫秒。
    pub ms: u64,
}

/// 拆好的总单。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Split {
    /// 各厂的份额，上游在前。
    pub tasks: Vec<Task>,
    /// 没有厂会做、库里又不够的料，各还差多少。
    pub short: BTreeMap<Item, u64>,
    /// 各种中间货和原料一共要用多少，不含总单要的成品。
    pub uses: BTreeMap<Item, u64>,
}

struct Makers<'a> {
    floors: &'a [Floor],
    products: Vec<BTreeSet<Item>>,
}

impl Makers<'_> {
    fn of(&self, item: Item) -> Vec<usize> {
        let all = self.products.iter().enumerate();
        all.filter(|(_, p)| p.contains(&item))
            .map(|(i, _)| i)
            .collect()
    }

    fn visit(&self, item: Item, seen: &mut BTreeSet<Item>, out: &mut Vec<Item>) {
        if !seen.insert(item) {
            return;
        }
        let loads = self.of(item).into_iter();
        let inputs: BTreeSet<Item> = loads
            .filter_map(|f| self.floors[f].load(item, 1))
            .flat_map(|l| l.inputs.into_keys())
            .collect();
        for input in inputs {
            self.visit(input, seen, out);
        }
        out.push(item);
    }
}

/// 把 `qty` 件 `goal` 拆到各座厂。`have` 答库里和各厂手上某种料一共有多少，
/// 成品不从里面扣。没有一座厂会做 `goal` 时为 `None`。
pub fn split(
    goal: Item,
    qty: u64,
    floors: &[Floor],
    have: &mut dyn FnMut(Item) -> u64,
) -> Option<Split> {
    let makers = Makers {
        floors,
        products: floors.iter().map(Floor::products).collect(),
    };
    if makers.of(goal).is_empty() {
        return None;
    }
    let mut order = Vec::new();
    makers.visit(goal, &mut BTreeSet::new(), &mut order);
    let mut need = BTreeMap::from([(goal, qty)]);
    let mut out = Split::default();
    let mut done = BTreeSet::new();
    for &item in order.iter().rev() {
        done.insert(item);
        let want = need.get(&item).copied().unwrap_or(0);
        let net = match item == goal {
            true => want,
            false => want.saturating_sub(have(item)),
        };
        if net == 0 {
            continue;
        }
        let who = makers.of(item);
        if who.is_empty() {
            out.short.insert(item, net);
            continue;
        }
        for (floor, qty) in share(item, net, &who, floors) {
            let Some(load) = floors[floor].load(item, qty) else {
                continue;
            };
            for (input, n) in load.inputs {
                *need.entry(input).or_default() += n;
                // 几座厂互相供料绕成圈时，已经排过的货只能靠库里的。
                if done.contains(&input) {
                    let lack = n.saturating_sub(have(input));
                    if lack > 0 {
                        *out.short.entry(input).or_default() += lack;
                    }
                }
            }
            out.tasks.push(Task {
                floor,
                item,
                qty,
                ms: load.ms,
            });
        }
    }
    need.remove(&goal);
    out.uses = need;
    out.tasks.reverse();
    Some(out)
}

/// 按速度分：单独做完全部要多久，倒过来就是份量。零头给最快的。
fn share(item: Item, net: u64, who: &[usize], floors: &[Floor]) -> Vec<(usize, u64)> {
    const SCALE: u128 = 1 << 40;
    let speed = |&f: &usize| {
        let ms = floors[f].load(item, net).map_or(u64::MAX, |l| l.ms);
        (f, SCALE / u128::from(ms.max(1)) + 1)
    };
    let speeds: Vec<(usize, u128)> = who.iter().map(speed).collect();
    let all: u128 = speeds.iter().map(|s| s.1).sum();
    let mut out: Vec<(usize, u64)> = (speeds.iter())
        .map(|&(f, s)| (f, (u128::from(net) * s / all) as u64))
        .collect();
    let given: u64 = out.iter().map(|o| o.1).sum();
    // 一样快时给排在前面的那座。
    let fast = (0..speeds.len()).max_by_key(|&i| (speeds[i].1, std::cmp::Reverse(i)));
    if let Some(i) = fast {
        out[i].1 += net - given;
    }
    out.retain(|o| o.1 > 0);
    out
}
