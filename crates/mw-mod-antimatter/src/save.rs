//! 存档。

use std::collections::BTreeMap;

use mw_antimatter::{Bottle, Maker, Target, Trap, TrapSize};
use mw_world::{put_pos, take_pos, BlockPos};

use crate::dock::Run;
use crate::{AntimatterSite, Cell};

const VERSION: u8 = 2;
const CELLS: [Cell; 5] = [
    Cell::Target,
    Cell::Trap(TrapSize::Small),
    Cell::Trap(TrapSize::Large),
    Cell::Power,
    Cell::Dock,
];

type Entry = (BlockPos, Cell, u64, u64);

impl AntimatterSite {
    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend(self.pending.to_le_bytes());
        out.extend(self.dumped.to_le_bytes());
        out.extend((self.cells.len() as u32).to_le_bytes());
        for (&pos, cell) in &self.cells {
            put_pos(&mut out, pos);
            out.push(CELLS.iter().position(|c| c == cell).unwrap_or(0) as u8);
            let (a, b) = match (self.makers.get(&pos), self.traps.get(&pos)) {
                (Some(maker), _) => maker.progress(),
                (_, Some(trap)) => (trap.stored(), trap.reserve_millis()),
                _ => (0, 0),
            };
            out.extend(a.to_le_bytes());
            out.extend(b.to_le_bytes());
        }
        out.extend((self.runs.len() as u32).to_le_bytes());
        for (&from, run) in &self.runs {
            put_pos(&mut out, from);
            put_pos(&mut out, run.to);
            for n in [run.bottle.units(), run.bottle.left_millis(), run.travel] {
                out.extend(n.to_le_bytes());
            }
        }
        out
    }

    /// 从字节读回，替换现有状态；读不出时保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (pending, dumped, entries, runs) = read(bytes).ok_or("反物质状态损坏")?;
        self.cells = BTreeMap::new();
        self.makers.clear();
        self.traps.clear();
        self.runs = runs.into_iter().collect();
        (self.pending, self.dumped) = (pending, dumped);
        for (pos, cell, a, b) in entries {
            self.insert(pos, cell);
            match cell {
                Cell::Target => {
                    let maker = Maker::restore(Target::Dedicated, (a, b));
                    self.makers.insert(pos, maker);
                }
                Cell::Trap(size) => {
                    self.traps.insert(pos, Trap::restore(size, a, b));
                }
                Cell::Power | Cell::Dock => {}
            }
        }
        Ok(())
    }
}

fn number(rest: &mut &[u8]) -> Option<u64> {
    let (head, tail) = rest.split_first_chunk::<8>()?;
    *rest = tail;
    Some(u64::from_le_bytes(*head))
}

fn count(rest: &mut &[u8]) -> Option<u32> {
    let (head, tail) = rest.split_first_chunk::<4>()?;
    *rest = tail;
    Some(u32::from_le_bytes(*head))
}

type Saved = (u64, u64, Vec<Entry>, Vec<(BlockPos, Run)>);

fn read(bytes: &[u8]) -> Option<Saved> {
    let (&VERSION, mut rest) = bytes.split_first()? else {
        return None;
    };
    let pending = number(&mut rest)?;
    let dumped = number(&mut rest)?;
    let mut out = Vec::new();
    for _ in 0..count(&mut rest)? {
        let pos = take_pos(&mut rest).ok()?;
        let (&code, tail) = rest.split_first()?;
        rest = tail;
        let cell = *CELLS.get(usize::from(code))?;
        out.push((pos, cell, number(&mut rest)?, number(&mut rest)?));
    }
    let mut runs = Vec::new();
    for _ in 0..count(&mut rest)? {
        let from = take_pos(&mut rest).ok()?;
        let to = take_pos(&mut rest).ok()?;
        let bottle = Bottle::restore(number(&mut rest)?, number(&mut rest)?);
        let travel = number(&mut rest)?;
        runs.push((from, Run { bottle, to, travel }));
    }
    rest.is_empty().then_some((pending, dumped, out, runs))
}
