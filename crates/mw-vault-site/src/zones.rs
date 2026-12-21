//! 分区的事实：每张网由哪一格代表、有几块控制核、贴着控制核的处理核有几路。

use std::collections::BTreeMap;

use mw_world::BlockPos;

use crate::role::Role;
use crate::site::Site;

/// 一个分区。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneFacts {
    /// 区内位置最小的导电格。摆放没变时稳定。
    pub key: BlockPos,
    pub cores: u32,
    pub lanes: u32,
}

impl Site {
    /// 全部分区，按网络序号。
    pub fn zones(&self) -> Vec<ZoneFacts> {
        let mut found: BTreeMap<usize, ZoneFacts> = BTreeMap::new();
        for (&[x, y, z], &label) in self.labels() {
            let key = BlockPos::new(x, y, z);
            let zone = found.entry(label).or_insert(ZoneFacts {
                key,
                cores: 0,
                lanes: 0,
            });
            zone.key = zone.key.min(key);
            if self.role_at(key) == Some(Role::Core) {
                zone.cores += 1;
            }
        }
        // 一个处理核贴着几块控制核也只算一次。
        for (pos, role) in self.placed() {
            let Role::Processor(lanes) = role else {
                continue;
            };
            let label = mw_world::Face::ALL.iter().find_map(|&f| {
                let n = pos.neighbor(f);
                let core = self.role_at(n) == Some(Role::Core);
                core.then(|| self.labels().get(&[n.x, n.y, n.z]).copied())?
            });
            if let Some(zone) = label.and_then(|l| found.get_mut(&l)) {
                zone.lanes += u32::from(lanes);
            }
        }
        found.into_values().collect()
    }

    /// `pos` 归属分区的代表格。线缆和控制核看自己那张网，设备看它挨着的那张。
    pub fn zone_key(&self, pos: BlockPos) -> Option<BlockPos> {
        let label = self.label_at(pos)?;
        self.labels()
            .iter()
            .filter(|(_, &l)| l == label)
            .map(|(&[x, y, z], _)| BlockPos::new(x, y, z))
            .min()
    }
}
