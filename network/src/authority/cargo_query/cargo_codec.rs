//! `MWG1` 回复里的在途货段。

use super::MAX_MARKS;
use crate::cells;
use anyhow::{bail, ensure, Result};
use mw_coord::Coord;
use mw_factory_host::CargoMark;

/// 一包货最长占多少字节。
pub(super) const MAX_ENTRY: usize = 3 * cells::BYTES + 1 + 2 + 2 + 2 + 4;

/// 编码为规范小端字节。
pub fn encode_marks(marks: &[CargoMark]) -> Result<Vec<u8>> {
    ensure!(marks.len() <= MAX_MARKS, "too many cargo marks");
    let mut out = Vec::with_capacity(4 + marks.len() * MAX_ENTRY);
    out.extend_from_slice(&(marks.len() as u32).to_le_bytes());
    for m in marks {
        out.extend_from_slice(&cells::bytes(m.cell));
        out.push(u8::from(m.from.is_some()) | (u8::from(m.to.is_some()) << 1));
        for side in [m.from, m.to].into_iter().flatten() {
            out.extend_from_slice(&cells::bytes(side));
        }
        out.extend_from_slice(&(m.permille.min(1000) as u16).to_le_bytes());
        out.extend_from_slice(&(m.rate.min(u32::from(u16::MAX)) as u16).to_le_bytes());
        out.extend_from_slice(&(m.count.min(u32::from(u16::MAX)) as u16).to_le_bytes());
        out.extend_from_slice(&m.color.to_le_bytes());
    }
    Ok(out)
}

pub(super) struct Cur<'a>(pub(super) &'a [u8]);

impl Cur<'_> {
    pub(super) fn take(&mut self, n: usize) -> Result<&[u8]> {
        ensure!(self.0.len() >= n, "truncated cargo reply");
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    pub(super) fn pos(&mut self) -> Result<[Coord; 3]> {
        cells::only(self.take(cells::BYTES)?)
    }
}

/// 解码并拒绝超量、截断、多余字节和未知标志。
pub fn decode_marks(bytes: &[u8]) -> Result<Vec<CargoMark>> {
    let mut r = Cur(bytes);
    let n = u32::from_le_bytes(r.take(4)?.try_into()?) as usize;
    ensure!(n <= MAX_MARKS, "too many cargo marks");
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let cell = r.pos()?;
        let flags = r.take(1)?[0];
        if flags > 3 {
            bail!("invalid cargo flags");
        }
        let from = if flags & 1 != 0 { Some(r.pos()?) } else { None };
        let to = if flags & 2 != 0 { Some(r.pos()?) } else { None };
        let permille = u32::from(u16::from_le_bytes(r.take(2)?.try_into()?));
        let rate = u32::from(u16::from_le_bytes(r.take(2)?.try_into()?));
        let count = u32::from(u16::from_le_bytes(r.take(2)?.try_into()?));
        let color = u32::from_le_bytes(r.take(4)?.try_into()?);
        out.push(CargoMark {
            cell,
            from,
            to,
            permille: permille.min(1000),
            rate,
            count,
            color,
        });
    }
    ensure!(r.0.is_empty(), "trailing cargo bytes");
    Ok(out)
}
