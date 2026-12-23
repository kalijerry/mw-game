//! 存档：见过的交换机柜和服务器机柜。

use std::collections::BTreeSet;

use mw_world::{put_pos, take_pos, BlockPos};

use crate::DataSite;

const VERSION: u8 = 1;

impl DataSite {
    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        for set in [&self.switches, &self.racks] {
            out.extend((set.len() as u32).to_le_bytes());
            for &p in set {
                put_pos(&mut out, p);
            }
        }
        out
    }

    /// 从字节读回，替换现有状态；读不出时保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (switches, racks) = read(bytes).ok_or("机房状态损坏")?;
        self.switches = switches;
        self.racks = racks;
        Ok(())
    }
}

type Sets = (BTreeSet<BlockPos>, BTreeSet<BlockPos>);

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
    let found = (set()?, set()?);
    rest.is_empty().then_some(found)
}
