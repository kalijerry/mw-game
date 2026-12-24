//! 从 `channels` 拆出：`allocate_with`、`allocate_net`。

use super::*;

impl Layout {
    /// 用给定的容量算法分配。
    pub fn allocate_with(&self, capacity: &dyn Capacity) -> Allocation {
        let mut verdicts = BTreeMap::new();
        let (comps, labels) = self.components();
        // 设备夹在几张网之间时归先发现的那张。
        let owner = |at: Cell| {
            self.around(at)
                .filter_map(|n| labels.get(&n).copied())
                .min()
        };
        let mut members: Vec<Vec<DeviceId>> = vec![Vec::new(); comps.len()];
        for (&id, &(_, at)) in &self.devices {
            match owner(at) {
                Some(i) => members[i].push(id),
                None => {
                    verdicts.insert(id, Verdict::Unreachable);
                }
            }
        }
        let nets = comps
            .iter()
            .zip(members)
            .map(|(comp, ids)| self.allocate_net(capacity, comp, &ids, &mut verdicts))
            .collect();
        Allocation {
            verdicts,
            labels,
            nets,
        }
    }

    /// `ids` 按编号升序。
    pub(super) fn allocate_net(
        &self,
        capacity: &dyn Capacity,
        comp: &BTreeSet<Cell>,
        ids: &[DeviceId],
        out: &mut BTreeMap<DeviceId, Verdict>,
    ) -> NetUsage {
        let cores: BTreeSet<Cell> = comp
            .iter()
            .filter(|c| self.cores.contains(*c))
            .copied()
            .collect();
        let small = cores.is_empty();
        let total = capacity.total(u32::try_from(cores.len()).unwrap_or(u32::MAX));
        let (sources, full) = if small {
            // 小网以编号最小的设备为起点。
            let start = ids.first().map_or_else(BTreeSet::new, |id| {
                self.around(self.devices[id].1)
                    .filter(|n| comp.contains(n))
                    .collect()
            });
            (start, Verdict::NeedsController)
        } else {
            (cores, Verdict::NoChannel)
        };
        let dist = distances(comp, &sources, |c| self.around(c));
        // 夹在两张网之间的小网起点可能连不上本网的某些格，按不可达处理。
        let mut order: Vec<(u32, DeviceId)> = ids
            .iter()
            .filter_map(|&id| {
                let near = self
                    .around(self.devices[&id].1)
                    .filter_map(|n| dist.get(&n).copied())
                    .min();
                if near.is_none() {
                    out.insert(id, Verdict::Unreachable);
                }
                near.map(|d| (d + 1, id))
            })
            .collect();
        if !small {
            order.sort_unstable();
        }
        let mut usage = NetUsage {
            total,
            ..NetUsage::default()
        };
        for (hops, id) in order {
            if usage.used < total {
                usage.used += 1;
                out.insert(id, Verdict::Online { hops });
            } else {
                usage.offline.push(id);
                out.insert(id, full.clone());
            }
        }
        usage.offline.sort_unstable();
        usage
    }
}
