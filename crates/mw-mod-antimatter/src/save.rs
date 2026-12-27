//! 存档。

use std::collections::BTreeMap;

use mw_antimatter::{Maker, Target, Trap, TrapSize};
use mw_world::{put_pos, take_pos, BlockPos};

use crate::{AntimatterSite, Cell};

const VERSION: u8 = 1;
const CELLS: [Cell; 4] = [
    Cell::Target,
    Cell::Trap(TrapSize::Small),
    Cell::Trap(TrapSize::Large),
    Cell::Power,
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
        out
    }

    /// 从字节读回，替换现有状态；读不出时保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (pending, dumped, entries) = read(bytes).ok_or("反物质状态损坏")?;
        self.cells = BTreeMap::new();
        self.makers.clear();
        self.traps.clear();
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
                Cell::Power => {}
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

fn read(bytes: &[u8]) -> Option<(u64, u64, Vec<Entry>)> {
    let (&VERSION, mut rest) = bytes.split_first()? else {
        return None;
    };
    let pending = number(&mut rest)?;
    let dumped = number(&mut rest)?;
    let (head, mut rest) = rest.split_first_chunk::<4>()?;
    let mut out = Vec::new();
    for _ in 0..u32::from_le_bytes(*head) {
        let pos = take_pos(&mut rest).ok()?;
        let (&code, tail) = rest.split_first()?;
        rest = tail;
        let cell = *CELLS.get(usize::from(code))?;
        out.push((pos, cell, number(&mut rest)?, number(&mut rest)?));
    }
    rest.is_empty().then_some((pending, dumped, out))
}
