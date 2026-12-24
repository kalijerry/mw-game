//! 从 `magic_essence_network_storage` 拆出：`insert`、`withdraw`、`pull` 等。

use super::*;

/// 转换口：把谐罐里的谐质吸入网络，返回吸入量并从罐里扣掉。
pub fn tank_to_network(net: &mut Network, k: Kind, tank: &mut u32) -> u32 {
    let moved = net.insert(k, *tank);
    *tank -= moved;
    moved
}

/// 转换口：从网络放出最多 `room` 个自由谐质到谐罐，返回放出量。
pub fn network_to_tank(net: &mut Network, k: Kind, room: u32) -> u32 {
    net.withdraw(k, room)
}

impl Network {
    /// 存入网络，先填已有该种类的元件再填其他，返回实际存入量。
    pub fn insert(&mut self, k: Kind, n: u32) -> u32 {
        let mut left = n;
        for pass in 0..2 {
            for c in &mut self.cells {
                if (c.amount(k) > 0) == (pass == 0) {
                    left -= c.deposit(k, left);
                }
            }
        }
        n - left
    }

    /// 取出最多 `n` 个自由谐质（不动预留），返回实际取出量。
    pub fn withdraw(&mut self, k: Kind, n: u32) -> u32 {
        self.pull(k, n.min(self.available(k)))
    }

    pub(super) fn pull(&mut self, k: Kind, n: u32) -> u32 {
        let mut left = n;
        for c in &mut self.cells {
            left -= c.take(k, left);
        }
        n - left
    }

    /// 终端预览：按清单算缺口（只算自由量），不改网络。
    pub fn shortfall(&self, need: &Amounts) -> Amounts {
        need.iter()
            .filter_map(|(&k, &n)| {
                let miss = n.saturating_sub(self.available(k));
                (miss > 0).then_some((k, miss))
            })
            .collect()
    }

    /// 终端下单：整批预留，缺口不空则整单失败并返回缺口。批次号已存在也失败（缺口为空表示重号）。
    pub fn order(&mut self, batch: u32, need: &Amounts) -> Result<(), Amounts> {
        let miss = self.shortfall(need);
        if !miss.is_empty() || self.reserved.contains_key(&batch) {
            return Err(miss);
        }
        self.reserved.insert(batch, need.clone());
        Ok(())
    }
}

impl SupplyPort {
    /// 经过 `dt_ms` 毫秒，为 `batch` 领取预留谐质（按种类顺序），返回领到的量。
    /// 领走的量同时从库存和预留里扣掉；批次领完后清单作废，零头清零。
    pub fn claim(&mut self, net: &mut Network, batch: u32, dt_ms: u32) -> Amounts {
        let mut out = Amounts::new();
        let Some(mut list) = net.reserved.remove(&batch) else {
            self.carry_milli = 0;
            return out;
        };
        let budget = self.carry_milli + dt_ms * SUPPLY_PER_S;
        let mut left = budget / 1000;
        let spent = left;
        for (k, n) in list.iter_mut() {
            let got = net.pull(*k, (*n).min(left));
            *n -= got;
            left -= got;
            if got > 0 {
                out.insert(*k, got);
            }
        }
        list.retain(|_, n| *n > 0);
        let used = spent - left;
        if list.is_empty() {
            self.carry_milli = 0;
        } else {
            self.carry_milli = (budget - used * 1000).min(999);
            net.reserved.insert(batch, list);
        }
        out
    }
}
