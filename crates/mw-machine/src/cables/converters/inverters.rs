//! 光伏板接了哪种逆变器。规则在 [`mw_power::inverter`]。

use super::{root, ConverterBlock, Converters};
use crate::cables::skeleton::CableIndex;
use crate::cables::Network;
use mw_power::inverter::{central_bonus, Inverter, STRING_BONUS};
use mw_power::LinkKind;
use mw_world::{BlockPos, Face};
use std::collections::BTreeMap;

impl Converters {
    /// 每块光伏板因逆变器多出的千分比。`panels` 是板的位置，没有增益的不列。
    pub(in crate::cables) fn inverter_bonus(
        &mut self,
        net: &Network,
        cables: &CableIndex,
        panels: &[BlockPos],
    ) -> BTreeMap<BlockPos, u32> {
        let mut parent: Vec<usize> = (0..net.nodes).collect();
        for l in &net.links {
            if matches!(l.kind, LinkKind::Cable { .. }) {
                let (a, b) = (root(&mut parent, l.a), root(&mut parent, l.b));
                parent[a.max(b)] = a.min(b);
            }
        }
        let mut wired: BTreeMap<usize, Vec<BlockPos>> = BTreeMap::new();
        for &p in panels {
            if let Some(&n) = net.attach.get(&p) {
                wired.entry(root(&mut parent, n)).or_default().push(p);
            }
        }
        let mut out: BTreeMap<BlockPos, u32> = panels
            .iter()
            .filter(|&&p| {
                self.beside(p)
                    .any(|b| b == ConverterBlock::Inverter(Inverter::String))
            })
            .map(|&p| (p, STRING_BONUS))
            .collect();
        let mut counted = BTreeMap::new();
        for (&pos, &kind) in &self.at {
            if kind != ConverterBlock::Inverter(Inverter::Central) {
                continue;
            }
            // 逆变站和滤波组一样，认贴着它的电缆。没接线也记一笔，读数显示 0 块。
            let wired_here = Face::ALL
                .iter()
                .filter_map(|&f| cables.get(pos.neighbor(f)))
                .find_map(|n| wired.get(&root(&mut parent, n)));
            counted.insert(pos, wired_here.map_or(0, Vec::len));
            let Some(served) = wired_here else {
                continue;
            };
            let bonus = central_bonus(served.len(), self.heat_at(pos));
            for &p in served {
                let best = out.entry(p).or_insert(0);
                *best = bonus.max(*best);
            }
        }
        self.served = counted;
        out
    }
}
