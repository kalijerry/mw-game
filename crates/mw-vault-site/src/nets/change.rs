//! 从 `nets` 拆出：`change`、`stock_net_stock`。

use super::*;

impl Stock for NetStock<'_> {
    fn total(&self, medium: Medium, key: Key) -> u64 {
        self.view().index.total(medium, key)
    }

    fn listing(&self, medium: Medium) -> BTreeMap<Key, u64> {
        self.view().index.listing(medium)
    }

    fn insert(&mut self, medium: Medium, key: Key, n: u64) -> Deposit {
        let mut left = n;
        while left > 0 {
            let Some(id) = self.view().index.next_deposit(medium, key) else {
                break;
            };
            left -= self.change(id, key, |d| d.insert(key, left).taken);
        }
        let reason = (left > 0).then(|| {
            let racks = self.view().base.values();
            let all = racks.flat_map(|&p| disks(&self.racks.racks, p));
            refusal(all.map(|(_, d)| (true, d)), medium, key)
        });
        Deposit {
            stored: n - left,
            rest: left,
            reason,
        }
    }

    fn extract(&mut self, medium: Medium, key: Key, n: u64) -> u64 {
        let mut got = 0;
        while got < n {
            let Some(id) = self.view().index.next_withdraw(medium, key) else {
                break;
            };
            got += self.change(id, key, |d| d.extract(key, n - got));
        }
        got
    }

    fn available(&self) -> BTreeMap<(Medium, Key), u64> {
        self.view().index.available()
    }
}

impl NetStock<'_> {
    /// 就地改一张盘里的一种资源，并同步到登记了这张盘的全部索引。
    pub(super) fn change(
        &mut self,
        id: StoreId,
        key: Key,
        f: impl FnOnce(&mut Store) -> u64,
    ) -> u64 {
        let slot = (id % SLOTS as u64) as usize;
        let rack = self.view().base[&(id - slot as u64)];
        let Racks { racks, nets } = &mut *self.racks;
        let disk = racks.get_mut(&rack).and_then(|s| s[slot].as_mut());
        let disk = disk.expect("索引只指向现有的盘");
        let before = Mark::of(disk, key);
        let n = f(disk);
        for v in nets.by_rack.get(&rack).into_iter().flatten() {
            if let Some(view) = nets.views.get_mut(v) {
                view.index.moved(id, disk, key, before);
            }
        }
        n
    }
}
