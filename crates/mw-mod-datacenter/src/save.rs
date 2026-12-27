//! 存档：见过的交换机柜和几种机柜。第 2 版没有分型机柜，第 3 版只有调度型。

use std::collections::{BTreeMap, BTreeSet};

use mw_world::{put_pos, take_pos, BlockPos};

use crate::{DataSite, Model};

const VERSION: u8 = 4;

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
        out.extend((self.models.len() as u32).to_le_bytes());
        for (&p, model) in &self.models {
            put_pos(&mut out, p);
            out.push(model.code());
        }
        out
    }

    /// 从字节读回，替换现有状态；读不出时保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let ([switches, racks, optical], models) = read(bytes).ok_or("机房状态损坏")?;
        self.switches = switches;
        self.racks = racks;
        self.optical = optical;
        self.models = models;
        Ok(())
    }
}

type Saved = ([BTreeSet<BlockPos>; 3], BTreeMap<BlockPos, Model>);

fn count(rest: &mut &[u8]) -> Option<u32> {
    let (head, tail) = rest.split_first_chunk::<4>()?;
    *rest = tail;
    Some(u32::from_le_bytes(*head))
}

fn set(rest: &mut &[u8]) -> Option<BTreeSet<BlockPos>> {
    let mut out = BTreeSet::new();
    for _ in 0..count(rest)? {
        out.insert(take_pos(rest).ok()?).then_some(())?;
    }
    Some(out)
}

fn read(bytes: &[u8]) -> Option<Saved> {
    let (&version, mut rest) = bytes.split_first()?;
    if !(2..=VERSION).contains(&version) {
        return None;
    }
    let sets = [set(&mut rest)?, set(&mut rest)?, set(&mut rest)?];
    let mut models = BTreeMap::new();
    if version == 3 {
        models.extend(set(&mut rest)?.into_iter().map(|p| (p, Model::Sched)));
    } else if version == VERSION {
        for _ in 0..count(&mut rest)? {
            let pos = take_pos(&mut rest).ok()?;
            let (&code, tail) = rest.split_first()?;
            rest = tail;
            let model = Model::from_code(code)?;
            models.insert(pos, model).is_none().then_some(())?;
        }
    }
    rest.is_empty().then_some((sets, models))
}
