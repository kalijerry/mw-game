//! 把上次以来的方块变化整理成进日志的记录。
use super::{journal::Delta, Decks};
use mw_fleet::BlockLog;
use mw_space_store::SpaceKey;

impl Decks {
    /// 上次以来载具和大环的方块变化。
    pub(super) fn take_deltas(&mut self) -> Vec<Delta> {
        self.prune_enemies();
        let keys: Vec<SpaceKey> = self
            .spaces
            .iter()
            .filter(|(_, s)| s.wrap().is_none())
            .map(|(k, _)| k)
            .collect();
        let mut out = std::mem::take(&mut self.pending);
        out.extend(self.ring_deltas());
        let works = self.take_works();
        if !works.is_empty() {
            out.push(Delta::Works(works));
        }
        self.known.retain(|k, _| {
            let still = keys.binary_search(k).is_ok();
            if !still {
                self.running.touch(*k);
                out.push(Delta::Remove(*k));
            }
            still
        });
        for key in keys {
            let fresh = !self.known.contains_key(&key);
            // 只有首次交接的 Put 需要附加数据。现有载具在完整存档时统一写入当前状态。
            if fresh {
                if let Some(yard) = &self.yard {
                    yard.fleet.write_note(&mut self.spaces, key);
                }
            }
            let Some(space) = self.spaces.get_mut(key) else {
                continue;
            };
            let changes = space.take_changes();
            if fresh {
                out.push(Delta::Put(key, space.note().to_vec(), space.cells()));
                self.known.insert(key, BlockLog::new(self.stamp));
            } else if !changes.is_empty() {
                if let Some(log) = self.known.get_mut(&key) {
                    log.record(self.stamp, changes.iter().map(|c| c.pos));
                }
                let cells = changes.into_iter().map(|c| (c.pos, c.new)).collect();
                out.push(Delta::Set(key, cells));
            } else {
                continue;
            }
            self.running.touch(key);
            self.stamp += 1;
        }
        out
    }
}
