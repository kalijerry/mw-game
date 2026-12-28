//! 存档：见过的线路方块，和走通的线各投运了多久。

use mw_gridline::{Cell, Line, Pos, MAX_TOWERS};
use mw_world::{put_pos, take_pos};

use crate::site::{at, key, GridlineSite, Run};

const VERSION: u8 = 1;
const CELLS: [Cell; 6] = [
    Cell::Bay,
    Cell::Switchgear,
    Cell::Transformer,
    Cell::Straight,
    Cell::Corner,
    Cell::Terminal,
];

impl GridlineSite {
    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend((self.cells.len() as u32).to_le_bytes());
        for (&p, &cell) in &self.cells {
            put_pos(&mut out, at(p));
            let code = CELLS.iter().position(|&c| c == cell).unwrap_or(0);
            out.push(code as u8);
        }
        out.extend((self.runs.len() as u32).to_le_bytes());
        for run in &self.runs {
            for &bay in &run.line.bays {
                put_pos(&mut out, at(bay));
            }
            out.extend((run.line.towers.len() as u32).to_le_bytes());
            for &tower in &run.line.towers {
                put_pos(&mut out, at(tower));
            }
            out.extend(run.line.length.to_le_bytes());
            out.extend(run.done_ms.to_le_bytes());
        }
        out
    }

    /// 从字节读回，替换现有状态；读不出时保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (cells, runs) = read(&mut Reader(bytes)).ok_or("线路状态损坏")?;
        self.cells = cells.into_iter().collect();
        self.runs = runs;
        self.wires = crate::wires::spans(&self.cells);
        Ok(())
    }
}

/// 读出的方块和线路。
type Parts = (Vec<(Pos, Cell)>, Vec<Run>);

fn read(r: &mut Reader<'_>) -> Option<Parts> {
    if r.take()? != [VERSION] {
        return None;
    }
    let mut cells = Vec::new();
    for _ in 0..r.count()? {
        let p = r.pos()?;
        let [code] = r.take()?;
        cells.push((p, *CELLS.get(usize::from(code))?));
    }
    let mut runs = Vec::new();
    for _ in 0..r.count()? {
        let bays = [r.pos()?, r.pos()?];
        let n = r.count()? as usize;
        if n > MAX_TOWERS + 1 {
            return None;
        }
        let towers = (0..n).map(|_| r.pos()).collect::<Option<Vec<_>>>()?;
        let length = u64::from_le_bytes(r.take()?);
        let done_ms = u64::from_le_bytes(r.take()?);
        let line = Line {
            bays,
            towers,
            length,
        };
        runs.push(Run { line, done_ms });
    }
    r.0.is_empty().then_some((cells, runs))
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
        take_pos(&mut self.0).ok().map(key)
    }
}
