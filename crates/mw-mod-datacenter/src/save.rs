//! 存档：见过的交换机柜和两种机柜。

use std::collections::BTreeSet;

use mw_world::{put_pos, take_pos, BlockPos};

use crate::DataSite;

const VERSION: u8 = 2;

impl DataSite {
    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        for set in [&self.switches, &self.racks, &self.optical] {
            out.extend((set.len() as u32).to_le_bytes());
            for &p in set {
                put_pos(&mut out, p);
            }
        }
        out
    }

    /// 从字节读回，替换现有状态；读不出时保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let [switches, racks, optical] = read(bytes).ok_or("机房状态损坏")?;
        self.switches = switches;
        self.racks = racks;
        self.optical = optical;
        Ok(())
    }
}

type Sets = [BTreeSet<BlockPos>; 3];

fn read(bytes: &[u8]) -> Option<Sets> {
    let (&VERSION, mut rest) = bytes.split_first()? else {
        return None;
    };
    let mut set = || {
        let (head, tail) = rest.split_first_chunk::<4>()?;
        rest = tail;
        let mut out = BTreeSet::new();
        for _ in 0..u32::from_le_bytes(*head) {
            out.insert(take_pos(&mut rest).ok()?).then_some(())?;
        }
        Some(out)
    };
    let found = [set()?, set()?, set()?];
    rest.is_empty().then_some(found)
}
