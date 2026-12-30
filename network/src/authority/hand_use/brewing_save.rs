//! 服务端炼药台状态域（`authority-brewing`）的二进制存档编解码。

use super::brewing::{BrewingHost, DOMAIN};
use anyhow::{ensure, Context, Result};
use mw_coord::Coord;
use mw_sandbox::brewing::BrewingStand;
use mw_save::StateStore;
use std::collections::BTreeMap;

const MAGIC: &[u8; 4] = b"MWBR";
const VERSION: u8 = 1;

pub(super) fn load(
    store: &mut dyn StateStore,
) -> Result<BTreeMap<(String, [Coord; 3]), BrewingStand>> {
    let Some(bytes) = store.read_state(DOMAIN)? else {
        return Ok(BTreeMap::new());
    };
    let rest = bytes
        .strip_prefix(MAGIC)
        .context("brewing state bad magic")?;
    let (&ver, rest) = rest.split_first().context("brewing state truncated")?;
    ensure!(ver == VERSION, "brewing state version unsupported: {ver}");
    let (cnt_raw, mut rest) = rest
        .split_first_chunk::<4>()
        .context("brewing state truncated")?;
    let count = u32::from_le_bytes(*cnt_raw) as usize;
    let mut stands = BTreeMap::new();
    for _ in 0..count {
        let (dlen_raw, tail) = rest
            .split_first_chunk::<2>()
            .context("brewing state dim len")?;
        let dlen = usize::from(u16::from_le_bytes(*dlen_raw));
        ensure!(tail.len() >= dlen + 28, "brewing state entry truncated");
        let (dim_bytes, tail) = tail.split_at(dlen);
        let dim = std::str::from_utf8(dim_bytes)?.to_owned();
        let (px, tail) = tail.split_first_chunk::<8>().context("pos x")?;
        let (py, tail) = tail.split_first_chunk::<8>().context("pos y")?;
        let (pz, tail) = tail.split_first_chunk::<8>().context("pos z")?;
        let pos = [
            Coord::from_le_bytes(*px),
            Coord::from_le_bytes(*py),
            Coord::from_le_bytes(*pz),
        ];
        let (blen_raw, tail) = tail.split_first_chunk::<4>().context("body len")?;
        let blen = u32::from_le_bytes(*blen_raw) as usize;
        ensure!(tail.len() >= blen, "brewing state body truncated");
        let (body, tail) = tail.split_at(blen);
        let stand = BrewingStand::decode(body).context("brewing stand decode failed")?;
        stands.insert((dim, pos), stand);
        rest = tail;
    }
    ensure!(rest.is_empty(), "brewing state trailing bytes");
    Ok(stands)
}

pub(super) fn save(host: &BrewingHost, store: &mut dyn StateStore) -> Result<()> {
    if host.stands.is_empty() {
        store.remove_state(DOMAIN)?;
        return Ok(());
    }
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.extend_from_slice(&(host.stands.len() as u32).to_le_bytes());
    for ((dim, pos), stand) in &host.stands {
        let db = dim.as_bytes();
        out.extend_from_slice(&(db.len() as u16).to_le_bytes());
        out.extend_from_slice(db);
        for c in pos {
            out.extend_from_slice(&c.to_le_bytes());
        }
        let body = stand.encode();
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&body);
    }
    store.write_state(DOMAIN, &out)?;
    Ok(())
}
