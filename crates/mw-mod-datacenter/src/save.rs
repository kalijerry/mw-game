//! 存档：见过的交换机柜和几种机柜。第 2 版没有调度机柜那一组。

use std::collections::BTreeSet;

use mw_world::{put_pos, take_pos, BlockPos};

use crate::DataSite;

const VERSION: u8 = 3;

impl DataSite {
    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        for set in [&self.switches, &self.racks, &self.optical, &self.sched] {
            out.extend((set.len() as u32).to_le_bytes());
            for &p in set {
                put_pos(&mut out, p);
            }
        }
        out
    }

    /// 从字节读回，替换现有状态；读不出时保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let [switches, racks, optical, sched] = read(bytes).ok_or("机房状态损坏")?;
        self.switches = switches;
        self.racks = racks;
        self.optical = optical;
        self.sched = sched;
        Ok(())
    }
}

type Sets = [BTreeSet<BlockPos>; 4];

fn read(bytes: &[u8]) -> Option<Sets> {
    let (&version, mut rest) = bytes.split_first()?;
    if !(2..=VERSION).contains(&version) {
        return None;
    }
    let mut set = || {
        let (head, tail) = rest.split_first_chunk::<4>()?;
        rest = tail;
        let mut out = BTreeSet::new();
        for _ in 0..u32::from_le_bytes(*head) {
            out.insert(take_pos(&mut rest).ok()?).then_some(())?;
        }
        Some(out)
    };
    let old = [set()?, set()?, set()?];
    let sched = if version == 2 {
        BTreeSet::new()
    } else {
        set()?
    };
    let [switches, racks, optical] = old;
    let found = [switches, racks, optical, sched];
    rest.is_empty().then_some(found)
}
