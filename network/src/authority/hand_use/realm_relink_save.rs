//! 门路重连器状态存档编解码：按玩家保存上次出发格坐标（64 位 `Coord`）与下次可用游戏时刻。
//!
//! 记录格式：`MAGIC("MWRL") | VERSION(1) | count(u32 LE) |
//! [player(u64 LE) | has_back(u8) | back_x(i64 LE) | back_y(i64 LE) | back_z(i64 LE) |
//!  has_cd(u8) | ready_at_ms(u64 LE)]*`。
//! 域键为 `authority-realm-relink`；没有记录时删除该域。

use anyhow::{bail, ensure, Context, Result};
use mw_coord::Coord;
use mw_save::StateStore;
use std::collections::BTreeMap;

/// 服务端门路重连器状态域键。
pub(in crate::authority) const DOMAIN: &str = "authority-realm-relink";
const MAGIC: &[u8; 4] = b"MWRL";
const VERSION: u8 = 1;
const RECORD_BYTES: usize = 8 + 1 + 24 + 1 + 8;

/// 单个玩家的门路重连器记录。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::authority) struct Entry {
    /// 上次从重连器传送去矿厅前的出发格坐标。
    pub(super) back: Option<[Coord; 3]>,
    /// 冷却结束的游戏时刻（毫秒，`world.now_ms()`）。
    pub(super) ready_at_ms: Option<u64>,
}

impl Entry {
    pub(super) fn is_empty(self) -> bool {
        self.back.is_none() && self.ready_at_ms.is_none()
    }
}

/// 冷却时长：5 分钟（游戏毫秒）。
pub(super) const COOLDOWN_MS: u64 = 5 * 60 * 1000;

/// 权威服务端持有的门路重连器状态（出发点与冷却时刻按玩家持久化）。
#[derive(Default)]
pub(in crate::authority) struct RelinkHost {
    entries: BTreeMap<u64, Entry>,
}

impl RelinkHost {
    pub(in crate::authority) fn open(store: &mut dyn StateStore) -> Result<Self> {
        Ok(Self {
            entries: load(store)?,
        })
    }

    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        save(&self.entries, store)
    }

    pub(super) fn back(&self, player: u64) -> Option<[Coord; 3]> {
        self.entries.get(&player).and_then(|e| e.back)
    }

    pub(super) fn cooldown_left_ms(&self, player: u64, now_ms: u64) -> u64 {
        self.entries
            .get(&player)
            .and_then(|e| e.ready_at_ms)
            .map_or(0, |ready| ready.saturating_sub(now_ms))
    }

    pub(super) fn record_go(&mut self, player: u64, from: [Coord; 3], now_ms: u64) {
        self.entries.insert(
            player,
            Entry {
                back: Some(from),
                ready_at_ms: Some(now_ms.saturating_add(COOLDOWN_MS)),
            },
        );
    }

    pub(super) fn record_return(&mut self, player: u64, now_ms: u64) {
        self.entries.insert(
            player,
            Entry {
                back: None,
                ready_at_ms: Some(now_ms.saturating_add(COOLDOWN_MS)),
            },
        );
    }
}

pub(super) fn load(store: &mut dyn StateStore) -> Result<BTreeMap<u64, Entry>> {
    let Some(bytes) = store.read_state(DOMAIN)? else {
        return Ok(BTreeMap::new());
    };
    decode(&bytes)
}

pub(super) fn save(entries: &BTreeMap<u64, Entry>, store: &mut dyn StateStore) -> Result<()> {
    let non_empty: BTreeMap<u64, Entry> = entries
        .iter()
        .filter(|(_, e)| !e.is_empty())
        .map(|(&k, &v)| (k, v))
        .collect();
    if non_empty.is_empty() {
        store.remove_state(DOMAIN)?;
    } else {
        store.write_state(DOMAIN, &encode(&non_empty))?;
    }
    Ok(())
}

pub(super) fn encode(entries: &BTreeMap<u64, Entry>) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + 1 + 4 + entries.len() * RECORD_BYTES);
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (&player, entry) in entries {
        out.extend_from_slice(&player.to_le_bytes());
        match entry.back {
            Some([x, y, z]) => {
                out.push(1);
                out.extend_from_slice(&x.to_le_bytes());
                out.extend_from_slice(&y.to_le_bytes());
                out.extend_from_slice(&z.to_le_bytes());
            }
            None => {
                out.push(0);
                out.extend_from_slice(&[0u8; 24]);
            }
        }
        match entry.ready_at_ms {
            Some(ms) => {
                out.push(1);
                out.extend_from_slice(&ms.to_le_bytes());
            }
            None => {
                out.push(0);
                out.extend_from_slice(&0u64.to_le_bytes());
            }
        }
    }
    out
}

pub(super) fn decode(bytes: &[u8]) -> Result<BTreeMap<u64, Entry>> {
    let rest = bytes
        .strip_prefix(MAGIC)
        .ok_or_else(|| anyhow::anyhow!("{DOMAIN} bad magic"))?;
    let (&ver, rest) = rest.split_first().context("truncated version")?;
    if ver != VERSION {
        bail!("{DOMAIN} unsupported version {ver}");
    }
    let (count, mut rest) = rest
        .split_first_chunk::<4>()
        .ok_or_else(|| anyhow::anyhow!("{DOMAIN} truncated count"))?;
    let count = u32::from_le_bytes(*count) as usize;
    let mut out = BTreeMap::new();
    for _ in 0..count {
        let (rec, tail) = rest
            .split_first_chunk::<RECORD_BYTES>()
            .ok_or_else(|| anyhow::anyhow!("{DOMAIN} truncated entry"))?;
        let player = u64::from_le_bytes(rec[0..8].try_into().unwrap());
        let has_back = rec[8];
        ensure!(has_back <= 1, "{DOMAIN} invalid back flag");
        let back = (has_back == 1).then(|| {
            [
                i64::from_le_bytes(rec[9..17].try_into().unwrap()),
                i64::from_le_bytes(rec[17..25].try_into().unwrap()),
                i64::from_le_bytes(rec[25..33].try_into().unwrap()),
            ]
        });
        let has_cd = rec[33];
        ensure!(has_cd <= 1, "{DOMAIN} invalid cooldown flag");
        let ready_at_ms =
            (has_cd == 1).then(|| u64::from_le_bytes(rec[34..42].try_into().unwrap()));
        out.insert(player, Entry { back, ready_at_ms });
        rest = tail;
    }
    ensure!(rest.is_empty(), "{DOMAIN} trailing bytes");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_far_coords_and_rejects_corrupt_bytes() {
        let mut map = BTreeMap::new();
        map.insert(
            7,
            Entry {
                back: Some([5_000_000_000, 64, -3_000_000_000]),
                ready_at_ms: Some(300_500),
            },
        );
        map.insert(
            9,
            Entry {
                back: None,
                ready_at_ms: Some(12_345),
            },
        );
        let bytes = encode(&map);
        assert_eq!(decode(&bytes).unwrap(), map);
        assert!(decode(&bytes[..bytes.len() - 1]).is_err());
        let mut bad_magic = bytes.clone();
        bad_magic[0] = b'X';
        assert!(decode(&bad_magic).is_err());
        let mut bad_flag = bytes.clone();
        bad_flag[4 + 1 + 4 + 8] = 2;
        assert!(decode(&bad_flag).is_err());
        let mut extra = bytes;
        extra.push(0);
        assert!(decode(&extra).is_err());
    }
}
