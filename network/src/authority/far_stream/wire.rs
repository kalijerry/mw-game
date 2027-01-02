//! 有界瓦片与稀疏差分。旧基线始终只读，整份载荷校验成功才返回新记录。
use super::{Column, EditIndex, Key, Reply, Tile, COUNT, MAX_BYTES, MAX_NAMES, NAME_BYTES};
use anyhow::{ensure, Result};
use miniz_oxide::inflate::core::{decompress, inflate_flags, DecompressorOxide};
use miniz_oxide::inflate::TINFLStatus;
use mw_save::{Reader, Writer};

const FULL: u8 = 1;
const EDIT: u8 = 2;
pub(super) const CURRENT: u8 = 3;
pub(super) const WAIT: u8 = 4;
pub(super) const UNAVAILABLE: u8 = 5;
const MAX_RAW: usize = 90 * 1024;

pub(super) fn request(key: Key, known: EditIndex) -> Vec<u8> {
    Writer::new()
        .coord(key.at[0])
        .coord(key.at[1])
        .u8(key.step)
        .u64(known.version)
        .u64(known.digest)
        .finish()
}

fn header(r: &mut Reader<'_>) -> Result<(Key, EditIndex), String> {
    let key = Key {
        at: [r.coord()?, r.coord()?],
        step: r.u8()?,
    };
    let index = EditIndex {
        version: r.u64()?,
        digest: r.u64()?,
    };
    Ok((key, index))
}

pub(super) fn parse(bytes: &[u8]) -> Result<(Key, EditIndex)> {
    let mut r = Reader::new(bytes);
    let (key, index) = header(&mut r).map_err(anyhow::Error::msg)?;
    key.origin()?;
    ensure!(r.is_empty(), "trailing far request");
    Ok((key, index))
}

fn packed(tag: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::from([tag]);
    out.extend((payload.len() as u32).to_le_bytes());
    out.extend(miniz_oxide::deflate::compress_to_vec_zlib(payload, 1));
    out
}

fn write(tile: &Tile, previous: Option<&Tile>, digest: bool) -> Vec<u8> {
    let base = previous.map_or(0, |t| t.palette.len());
    let mut w = Writer::new();
    let index = EditIndex {
        digest: if digest { 0 } else { tile.index.digest },
        ..tile.index
    };
    w.bytes(&request(tile.key, index));
    if let Some(old) = previous {
        w.u64(old.index.version).u64(old.index.digest);
    }
    w.u16(base as u16).u16((tile.palette.len() - base) as u16);
    for name in &tile.palette[base..] {
        w.str(name);
    }
    if let Some(old) = previous {
        let changed = tile
            .columns
            .iter()
            .enumerate()
            .filter(|(i, c)| old.columns[*i] != **c);
        w.u16(changed.clone().count() as u16);
        for (i, c) in changed {
            w.u16(i as u16).coord(c.y).u16(c.paint);
        }
    } else {
        w.u16(COUNT as u16);
        for c in &tile.columns {
            w.coord(c.y).u16(c.paint);
        }
    }
    w.finish()
}

pub(super) fn digest(tile: &Tile) -> u64 {
    let hash = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, &write(tile, None, true));
    u64::from_le_bytes(hash.as_ref()[..8].try_into().unwrap())
}

pub(super) fn full(tile: &Tile) -> Vec<u8> {
    packed(FULL, &write(tile, None, false))
}

pub(super) fn delta(tile: &Tile, old: &Tile) -> Vec<u8> {
    packed(EDIT, &write(tile, Some(old), false))
}

pub(super) fn read(key: Key, bytes: &[u8], previous: Option<&Tile>) -> Result<Reply> {
    ensure!(bytes.len() <= MAX_BYTES, "far record too large");
    let (tag, n, body) = match bytes {
        [CURRENT] if previous.is_some() => return Ok(Reply::Current),
        [UNAVAILABLE] => return Ok(Reply::Unavailable),
        [WAIT, lo, hi] => return Ok(Reply::Wait(u16::from_le_bytes([*lo, *hi]))),
        [tag @ (FULL | EDIT), a, b, c, d, body @ ..] => {
            (*tag, u32::from_le_bytes([*a, *b, *c, *d]) as usize, body)
        }
        _ => anyhow::bail!("invalid far tag"),
    };
    ensure!((1..=MAX_RAW).contains(&n), "invalid far output length");
    let mut raw = vec![0; n];
    let flags = inflate_flags::TINFL_FLAG_PARSE_ZLIB_HEADER
        | inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    let (status, used, written) =
        decompress(&mut DecompressorOxide::new(), body, &mut raw, 0, flags);
    ensure!(
        status == TINFLStatus::Done && used == body.len() && written == n,
        "invalid far compressed data"
    );
    let old = if tag == EDIT {
        Some(previous.ok_or_else(|| anyhow::anyhow!("no far baseline"))?)
    } else {
        None
    };
    let tile = unpack(key, &raw, old).map_err(anyhow::Error::msg)?;
    ensure!(digest(&tile) == tile.index.digest, "far digest mismatch");
    Ok(if tag == EDIT {
        Reply::Edit(tile)
    } else {
        Reply::Tile(tile)
    })
}

fn unpack(key: Key, bytes: &[u8], old: Option<&Tile>) -> Result<Tile, String> {
    let mut r = Reader::new(bytes);
    let (read_key, index) = parse(r.bytes()?).map_err(|e| e.to_string())?;
    if read_key != key || index.version == 0 {
        return Err("invalid far tile key or version".into());
    }
    if let Some(base) = old {
        if base.key != key
            || r.u64()? != base.index.version
            || r.u64()? != base.index.digest
            || index.version <= base.index.version
        {
            return Err("mismatched far baseline".into());
        }
    }
    let mut palette = old.map(|t| t.palette.clone()).unwrap_or_default();
    let start = usize::from(r.u16()?);
    let count = usize::from(r.u16()?);
    if start != palette.len() || !(1..=MAX_NAMES).contains(&(start + count)) {
        return Err("invalid far palette size".into());
    }
    for _ in 0..count {
        let name = r.str()?;
        if name.is_empty() || name.len() > NAME_BYTES || palette.iter().any(|prev| prev == name) {
            return Err("invalid far material".into());
        }
        palette.push(name.to_owned());
    }
    let n = usize::from(r.u16()?);
    if n > COUNT || (old.is_none() && n != COUNT) {
        return Err("invalid far sample count".into());
    }
    let mut columns = old.map_or_else(|| vec![Column::default(); COUNT], |t| t.columns.clone());
    let mut next = 0;
    for i in 0..n {
        let slot = if old.is_none() {
            i
        } else {
            usize::from(r.u16()?)
        };
        let c = Column {
            y: r.coord()?,
            paint: r.u16()?,
        };
        if slot < next
            || slot >= COUNT
            || usize::from(c.paint) >= palette.len()
            || c.y.unsigned_abs() > mw_world::HORIZONTAL_LIMIT as u64
        {
            return Err("invalid far sample".into());
        }
        columns[slot] = c;
        next = slot + 1;
    }
    if !r.is_empty() {
        return Err("trailing far bytes".into());
    }
    Ok(Tile {
        key,
        index,
        palette,
        columns,
    })
}
