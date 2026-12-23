//! 载具走远了或挨近了，换到合适的物理区域。
use crate::fleet::{Fleet, State};
use std::collections::BTreeMap;

impl Fleet {
    /// 离区域原点太远的换一片，挨得近的并到一片。
    pub(crate) fn rehome(&mut self) {
        let mut keys = BTreeMap::new();
        let mut all = Vec::new();
        for (key, b) in &self.berths {
            let State::Live(id) = b.state else { continue };
            let (lo, hi) = b.bounds;
            let mid = std::array::from_fn(|i| f64::from(lo[i] + hi[i] + 1) / 2.0);
            keys.insert(id, (*key, b.loose, b.heading));
            all.push((id, self.pose_of(b).point_out(mid)));
        }
        for (id, to) in self.physics.moves(&all) {
            let Some(&(key, loose, heading)) = keys.get(&id) else {
                continue;
            };
            let Some(pose) = self.physics.pose(id) else {
                continue;
            };
            let memory = self.physics.memory(id).unwrap_or_default();
            let state = match self.physics.shift(id, to, loose, (&pose, &memory)) {
                Some(new) => State::Live(new),
                // 先冻结，下一步照方块重新放进物理。
                None => State::Frozen(heading.to_space(&pose), memory),
            };
            self.berths.entry(key).and_modify(|b| b.state = state);
        }
    }
}
