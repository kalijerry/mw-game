//! 世界里见过的束线方块。

use std::collections::{BTreeMap, BTreeSet};

use mw_beam::Terminal;
use mw_world::{put_pos, take_pos, BlockId, BlockPos, BlockRegistry, WorldEvent};

const VERSION: u8 = 1;

/// 一个束线方块是什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// 质子源。
    ProtonSource,
    /// 电子枪。
    ElectronSource,
    /// 真空管道。
    Pipe,
    /// 加速腔。
    Cavity,
    /// 聚焦磁铁。
    Quad,
    /// 弯转磁铁及档位。
    Bend(u8),
    /// 岔口：分束，或者储存环的注入引出点。
    Junction,
    /// 终端。
    End(Terminal),
    /// 泵组（给旁边的加速腔冷却）。
    Pump,
    /// 配电柜（给旁边的加速腔和磁铁供电）。
    Power,
}

const CELLS: [Cell; 16] = [
    Cell::ProtonSource,
    Cell::ElectronSource,
    Cell::Pipe,
    Cell::Cavity,
    Cell::Quad,
    Cell::Bend(1),
    Cell::Bend(2),
    Cell::Junction,
    Cell::End(Terminal::Implant),
    Cell::End(Terminal::Lithography),
    Cell::End(Terminal::Isotope),
    Cell::End(Terminal::Radiography),
    Cell::Pump,
    Cell::Power,
    Cell::End(Terminal::Heavy),
    Cell::End(Terminal::Antimatter),
];

/// 见过的束线。
#[derive(Debug, Default)]
pub struct BeamSite {
    kinds: BTreeMap<BlockId, Cell>,
    pub(crate) cells: BTreeMap<BlockPos, Cell>,
}

impl BeamSite {
    /// 按方块表认出 `names` 里的方块；名字不带 `base:`，方块表里没有的跳过。
    pub fn new(blocks: &dyn BlockRegistry, names: &[(&str, Cell)]) -> Self {
        let mut kinds = BTreeMap::new();
        for &(name, cell) in names {
            let Some(first) = blocks.lookup(&format!("base:{name}")) else {
                continue;
            };
            let turns = blocks.state(first).map_or(1, |s| s.kind.variants());
            kinds.extend((0..u32::from(turns)).map(|i| (BlockId(first.0 + i), cell)));
        }
        Self {
            kinds,
            cells: BTreeMap::new(),
        }
    }

    /// 跟着世界事件记下放置和拆除。返回束线变没变。
    pub fn apply(&mut self, events: &[WorldEvent]) -> bool {
        let mut changed = false;
        for event in events {
            let WorldEvent::BlockChanged { pos, new, .. } = *event else {
                continue;
            };
            changed |= match self.kinds.get(&new) {
                Some(&cell) => self.cells.insert(pos, cell) != Some(cell),
                None => self.cells.remove(&pos).is_some(),
            };
        }
        changed
    }

    /// `pos` 是不是见过的离子源。
    pub fn is_source(&self, pos: BlockPos) -> bool {
        matches!(
            self.cells.get(&pos),
            Some(Cell::ProtonSource | Cell::ElectronSource)
        )
    }

    /// 全部终端的位置。
    pub fn terminals(&self) -> BTreeSet<BlockPos> {
        let end = |(&pos, cell): (&BlockPos, &Cell)| matches!(cell, Cell::End(_)).then_some(pos);
        self.cells.iter().filter_map(end).collect()
    }

    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend((self.cells.len() as u32).to_le_bytes());
        for (&pos, cell) in &self.cells {
            put_pos(&mut out, pos);
            out.push(CELLS.iter().position(|c| c == cell).unwrap_or(0) as u8);
        }
        out
    }

    /// 从字节读回，替换现有状态；读不出时保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.cells = read(bytes).ok_or("束线状态损坏")?;
        Ok(())
    }
}

fn read(bytes: &[u8]) -> Option<BTreeMap<BlockPos, Cell>> {
    let (&VERSION, rest) = bytes.split_first()? else {
        return None;
    };
    let (head, mut rest) = rest.split_first_chunk::<4>()?;
    let mut out = BTreeMap::new();
    for _ in 0..u32::from_le_bytes(*head) {
        let pos = take_pos(&mut rest).ok()?;
        let (&code, tail) = rest.split_first()?;
        rest = tail;
        out.insert(pos, *CELLS.get(usize::from(code))?);
    }
    rest.is_empty().then_some(out)
}
