//! 未成形结构的搭建清单：单机从本机算，联机由服务端算好经机器窗口查询回给客户端。
//!
//! 版式：`PLN2 · 放错数 u32 · 种类数 u32 · [名长 u16 · 方块名 · 缺几个 u32] · 格数 u32 · [格 · 状态 u8]`，
//! 全部小端，格的写法见 [`mw_world::put_pos`]。超过 [`DIAGRAM_LIMIT`] 格的巨构不带逐格表。
//! 方块按名字传：服务端的编号跟存档走，和客户端的不一定相同。

use mw_mod_structure::PlanCell;
use mw_world::{put_pos, take_pos, BlockId, BlockPos, AIR};
use std::collections::BTreeMap;

/// 超过这么多格的巨构不画逐层图（画出来比屏幕高几百倍），只列缺得最多的几样。
pub const DIAGRAM_LIMIT: usize = 4096;
const MAGIC: &[u8] = b"PLN2";
/// 缺料种类上限。
const MAX_KINDS: usize = 256;

/// 一格现在的情况。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellState {
    /// 放对了。
    Present,
    /// 还空着（或区块没加载）。
    Missing,
    /// 放着别的方块。
    Wrong,
}

/// 一份搭建清单。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlanSheet {
    /// 放错方块的格数。
    pub wrong: u32,
    /// 每种首选方块还缺几个。
    pub need: Vec<(BlockId, u32)>,
    /// 逐格状态；巨构为空。
    pub cells: Vec<(BlockPos, CellState)>,
}

impl PlanSheet {
    /// 由逐格清单汇总。
    pub fn new(plan: &[PlanCell]) -> Self {
        let mut need: BTreeMap<u32, u32> = BTreeMap::new();
        let mut wrong = 0;
        let state = |c: &PlanCell| match (c.ok, c.found) {
            (true, _) => CellState::Present,
            (false, Some(b)) if b != AIR => CellState::Wrong,
            _ => CellState::Missing,
        };
        for c in plan.iter().filter(|c| !c.ok) {
            if let Some(first) = c.expected.first() {
                *need.entry(first.0).or_default() += 1;
            }
            wrong += u32::from(state(c) == CellState::Wrong);
        }
        let small = plan.len() <= DIAGRAM_LIMIT;
        Self {
            wrong,
            need: need
                .into_iter()
                .take(MAX_KINDS)
                .map(|(b, n)| (BlockId(b), n))
                .collect(),
            cells: plan
                .iter()
                .filter(|_| small)
                .map(|c| (c.pos, state(c)))
                .collect(),
        }
    }

    /// 这段窗口内容是不是搭建清单。
    pub fn matches(data: &[u8]) -> bool {
        data.starts_with(MAGIC)
    }

    /// 编码成窗口内容。`name` 查本方的方块名。
    pub fn encode<'a>(&self, name: impl Fn(BlockId) -> Option<&'a str>) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        let word = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());
        word(&mut out, self.wrong);
        word(&mut out, self.need.len() as u32);
        for &(block, n) in &self.need {
            let name = name(block).unwrap_or_default();
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            word(&mut out, n);
        }
        word(&mut out, self.cells.len() as u32);
        for &(p, state) in &self.cells {
            put_pos(&mut out, p);
            out.push(state as u8);
        }
        out
    }

    /// 解码并拒绝超量、截断、多余字节、不认识的方块名和未知状态。`id` 按名字查本方编号。
    pub fn decode(data: &[u8], id: impl Fn(&str) -> Option<BlockId>) -> Result<Self, String> {
        let bad = || "搭建清单内容无法解析".to_owned();
        let mut rest = data.strip_prefix(MAGIC).ok_or_else(bad)?;
        let mut take = |n: usize| {
            let (a, b) = rest.split_at_checked(n)?;
            rest = b;
            Some(a)
        };
        let word = |b: &[u8]| Some(u32::from_le_bytes(b.try_into().ok()?));
        let wrong = take(4).and_then(word).ok_or_else(bad)?;
        let kinds = take(4).and_then(word).ok_or_else(bad)? as usize;
        if kinds > MAX_KINDS {
            return Err(bad());
        }
        let mut need = Vec::with_capacity(kinds);
        for _ in 0..kinds {
            let len = take(2).and_then(|b| Some(u16::from_le_bytes(b.try_into().ok()?)));
            let name = take(usize::from(len.ok_or_else(bad)?)).ok_or_else(bad)?;
            let block = std::str::from_utf8(name).ok().and_then(&id);
            need.push((
                block.ok_or_else(bad)?,
                take(4).and_then(word).ok_or_else(bad)?,
            ));
        }
        let count = take(4).and_then(word).ok_or_else(bad)? as usize;
        if count > DIAGRAM_LIMIT {
            return Err(bad());
        }
        let mut cells = Vec::with_capacity(count);
        for _ in 0..count {
            let pos = take_pos(&mut rest).map_err(|_| bad())?;
            let (state, tail) = rest.split_first().ok_or_else(bad)?;
            rest = tail;
            let state = match state {
                0 => CellState::Present,
                1 => CellState::Missing,
                2 => CellState::Wrong,
                _ => return Err(bad()),
            };
            cells.push((pos, state));
        }
        if !rest.is_empty() {
            return Err(bad());
        }
        Ok(Self { wrong, need, cells })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_counts_what_is_missing_and_round_trips() {
        let cell = |x, found, ok| PlanCell {
            pos: BlockPos::new(x, -2, 3),
            expected: vec![BlockId(7)],
            found,
            ok,
        };
        let sheet = PlanSheet::new(&[
            cell(0, None, true),
            cell(1, Some(AIR), false),
            cell(2, Some(BlockId(9)), false),
        ]);
        assert_eq!(
            (sheet.wrong, sheet.need.clone()),
            (1, vec![(BlockId(7), 2)])
        );
        let bytes = sheet.encode(|_| Some("base:stone"));
        assert!(PlanSheet::matches(&bytes));
        // 收方按名字换成自己的编号。
        let id = |name: &str| (name == "base:stone").then_some(BlockId(42));
        let got = PlanSheet::decode(&bytes, id).unwrap();
        assert_eq!(got.need, vec![(BlockId(42), 2)]);
        assert_eq!((got.wrong, got.cells), (sheet.wrong, sheet.cells));
        assert!(PlanSheet::decode(&bytes, |_| None).is_err());
        assert!(PlanSheet::decode(&bytes[..bytes.len() - 1], id).is_err());
    }
}
