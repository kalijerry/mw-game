//! 服务端炼药锅状态域（`authority-cauldron`）的二进制存档编解码。

use super::cauldron::{CauldronHost, DOMAIN};
use anyhow::{ensure, Context, Result};
use mw_coord::Coord;
use mw_sandbox::cauldron::Cauldron;
use mw_save::StateStore;
use std::collections::BTreeMap;

const MAGIC: &[u8; 4] = b"MWCL";
const VERSION: u8 = 1;

pub(super) fn load(store: &mut dyn StateStore) -> Result<BTreeMap<(String, [Coord; 3]), Cauldron>> {
    let Some(bytes) = store.read_state(DOMAIN)? else {
        return Ok(BTreeMap::new());
    };
    let rest = bytes
        .strip_prefix(MAGIC)
        .context("cauldron state bad magic")?;
    let (&ver, rest) = rest.split_first().context("cauldron state truncated")?;
    ensure!(ver == VERSION, "cauldron state version unsupported: {ver}");
    let (cnt_raw, mut rest) = rest
        .split_first_chunk::<4>()
        .context("cauldron state truncated")?;
    let count = u32::from_le_bytes(*cnt_raw) as usize;
    let mut cauldrons = BTreeMap::new();
    for _ in 0..count {
        let (dlen_raw, tail) = rest.split_first_chunk::<2>().context("dim len")?;
        let dlen = usize::from(u16::from_le_bytes(*dlen_raw));
        ensure!(tail.len() >= dlen + 28, "cauldron entry truncated");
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
        ensure!(tail.len() >= blen, "cauldron body truncated");
        let (body, tail) = tail.split_at(blen);
        let cauldron = Cauldron::decode(body).context("cauldron decode failed")?;
        cauldrons.insert((dim, pos), cauldron);
        rest = tail;
    }
    ensure!(rest.is_empty(), "cauldron state trailing bytes");
    Ok(cauldrons)
}

pub(super) fn save(host: &CauldronHost, store: &mut dyn StateStore) -> Result<()> {
    if host.cauldrons.is_empty() {
        store.remove_state(DOMAIN)?;
        return Ok(());
    }
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.extend_from_slice(&(host.cauldrons.len() as u32).to_le_bytes());
    for ((dim, pos), cauldron) in &host.cauldrons {
        let db = dim.as_bytes();
        out.extend_from_slice(&(db.len() as u16).to_le_bytes());
        out.extend_from_slice(db);
        for c in pos {
            out.extend_from_slice(&c.to_le_bytes());
        }
        let body = cauldron.encode();
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&body);
    }
    store.write_state(DOMAIN, &out)?;
    Ok(())
}
