//! 存档：见过的方块和仓库里的货。

use std::collections::{BTreeMap, BTreeSet};

use mw_high_bay::{Bays, Pos};

use crate::site::HighBaySite;

const VERSION: u8 = 1;

impl HighBaySite {
    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        positions(&mut out, &self.desks);
        out.extend((self.cranes.len() as u32).to_le_bytes());
        for (p, turn) in &self.cranes {
            pos(&mut out, *p);
            out.push(*turn);
        }
        positions(&mut out, &self.racks);
        out.extend(self.bays.save());
        out
    }

    /// 从字节读回，替换现有状态；读不出时保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (desks, cranes, racks, bays) = read(&mut Reader(bytes)).ok_or("仓库状态损坏")?;
        self.desks = desks;
        self.cranes = cranes;
        self.racks = racks;
        self.bays = bays;
        Ok(())
    }
}

type Parts = (BTreeSet<Pos>, BTreeMap<Pos, u8>, BTreeSet<Pos>, Bays);

fn read(r: &mut Reader<'_>) -> Option<Parts> {
    if r.take()? != [VERSION] {
        return None;
    }
    let desks = r.positions()?;
    let mut cranes = BTreeMap::new();
    for _ in 0..r.count()? {
        let p = r.pos()?;
        let [turn] = r.take()?;
        if turn > 3 || cranes.insert(p, turn).is_some() {
            return None;
        }
    }
    let racks = r.positions()?;
    let bays = Bays::load(r.0).ok()?;
    // 每张操作台都要有自己的仓库，反过来也一样，不然货没人认。
    bays.desks()
        .eq(desks.iter().copied())
        .then_some((desks, cranes, racks, bays))
}

fn pos(out: &mut Vec<u8>, p: Pos) {
    out.extend(p.iter().flat_map(|c| c.to_le_bytes()));
}

fn positions(out: &mut Vec<u8>, all: &BTreeSet<Pos>) {
    out.extend((all.len() as u32).to_le_bytes());
    for p in all {
        pos(out, *p);
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, tail) = self.0.split_first_chunk::<N>()?;
        self.0 = tail;
        Some(*head)
    }

    fn count(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn pos(&mut self) -> Option<Pos> {
        let mut out = [0; 3];
        for c in &mut out {
            *c = i32::from_le_bytes(self.take()?);
        }
        Some(out)
    }

    fn positions(&mut self) -> Option<BTreeSet<Pos>> {
        let mut out = BTreeSet::new();
        for _ in 0..self.count()? {
            out.insert(self.pos()?).then_some(())?;
        }
        Some(out)
    }
}
