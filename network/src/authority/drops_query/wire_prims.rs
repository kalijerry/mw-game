//! `MWD2` varint、字符串与 64 位坐标读写原语。

use super::wire::MAX_DROP_FRAME;
use anyhow::{ensure, Context, Result};
use mw_coord::Coord;

pub(super) fn put_u64(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push(value as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

pub(super) fn put_i32_zz(out: &mut Vec<u8>, value: i32) {
    put_u64(out, ((value << 1) ^ (value >> 31)) as u32 as u64);
}

pub(super) fn put_opt_u32(out: &mut Vec<u8>, value: Option<u32>) {
    match value {
        None => out.push(0),
        Some(v) => {
            out.push(1);
            put_u64(out, u64::from(v));
        }
    }
}

pub(super) fn put_str(out: &mut Vec<u8>, value: &str) -> Result<()> {
    ensure!(!value.is_empty(), "empty string in drop frame");
    put_u64(out, value.len() as u64);
    out.extend_from_slice(value.as_bytes());
    Ok(())
}

pub(super) fn take_slice<'a>(cur: &mut &'a [u8], len: usize) -> Result<&'a [u8]> {
    let (head, tail) = cur.split_at_checked(len).context("truncated drop frame")?;
    *cur = tail;
    Ok(head)
}

pub(super) fn take_u8(cur: &mut &[u8]) -> Result<u8> {
    Ok(take_slice(cur, 1)?[0])
}

pub(super) fn take_u64(cur: &mut &[u8]) -> Result<u64> {
    let mut raw = 0u64;
    for (i, &b) in cur.iter().take(10).enumerate() {
        let part = u64::from(b & 0x7F);
        ensure!(!(i == 9 && part > 1 || i > 0 && b == 0), "bad drop varint");
        raw |= part << (7 * i);
        if b < 0x80 {
            *cur = &cur[i + 1..];
            return Ok(raw);
        }
    }
    anyhow::bail!("truncated drop varint")
}

pub(super) fn take_u32(cur: &mut &[u8]) -> Result<u32> {
    u32::try_from(take_u64(cur)?).context("drop u32 overflow")
}

pub(super) fn take_i32_zz(cur: &mut &[u8]) -> Result<i32> {
    let n = take_u32(cur)?;
    Ok((n >> 1) as i32 ^ -((n & 1) as i32))
}

pub(super) fn take_opt_u32(cur: &mut &[u8]) -> Result<Option<u32>> {
    match take_u8(cur)? {
        0 => Ok(None),
        1 => Ok(Some(take_u32(cur)?)),
        _ => anyhow::bail!("invalid optional space flag"),
    }
}

pub(super) fn take_str(cur: &mut &[u8]) -> Result<String> {
    let len = usize::try_from(take_u64(cur)?).context("drop string length overflow")?;
    ensure!(
        len > 0 && len <= MAX_DROP_FRAME,
        "invalid drop string length"
    );
    Ok(std::str::from_utf8(take_slice(cur, len)?)
        .context("invalid utf8 in drop frame")?
        .to_owned())
}

pub(super) fn take_count(cur: &mut &[u8], max: usize, label: &str) -> Result<usize> {
    let count =
        usize::try_from(take_u64(cur)?).with_context(|| format!("{label} count overflow"))?;
    ensure!(count <= max, "too many {label}");
    Ok(count)
}

pub(super) fn put_coord3(out: &mut Vec<u8>, p: [Coord; 3]) {
    p.into_iter().for_each(|v| mw_world::put_coord(out, v));
}

pub(super) fn take_coord3(cur: &mut &[u8]) -> Result<[Coord; 3]> {
    Ok([
        mw_world::take_coord(cur).context("bad drop coord")?,
        mw_world::take_coord(cur).context("bad drop coord")?,
        mw_world::take_coord(cur).context("bad drop coord")?,
    ])
}
