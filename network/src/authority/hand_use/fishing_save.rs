//! 服务端钓鱼抛竿状态的存档编解码。
//!
//! 记录格式：`MAGIC("MWSF") | VERSION(1) | count(u32 LE) | [player(u64 LE) | bite_at_ms(u64 LE) | told(u8)]*`。
//! 域键为 `authority-fishing`；没有在抛的线时删除该域，避免旧线复活。

use crate::authority::fishing::Cast;
use anyhow::{bail, ensure, Result};
use mw_sandbox::fishing::{Line, SAVE_DOMAIN};
use mw_save::StateStore;
use std::collections::BTreeMap;

/// 服务端抛竿状态域键。
pub(super) const DOMAIN: &str = "authority-fishing";
const MAGIC: &[u8; 4] = b"MWSF";
const VERSION: u8 = 1;

pub(in crate::authority) fn load(store: &mut dyn StateStore) -> Result<BTreeMap<u64, Cast>> {
    let Some(bytes) = store.read_state(DOMAIN)? else {
        return Ok(BTreeMap::new());
    };
    decode(&bytes)
}

pub(in crate::authority) fn save(
    casts: &BTreeMap<u64, Cast>,
    store: &mut dyn StateStore,
) -> Result<()> {
    if casts.is_empty() {
        store.remove_state(DOMAIN)?;
    } else {
        store.write_state(DOMAIN, &encode(casts))?;
    }
    Ok(())
}

pub(super) fn encode(casts: &BTreeMap<u64, Cast>) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + 1 + 4 + casts.len() * 17);
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.extend_from_slice(&(casts.len() as u32).to_le_bytes());
    for (&player, cast) in casts {
        out.extend_from_slice(&player.to_le_bytes());
        out.extend_from_slice(&cast.line.bite_at_ms.to_le_bytes());
        out.push(u8::from(cast.told));
    }
    out
}

pub(super) fn decode(bytes: &[u8]) -> Result<BTreeMap<u64, Cast>> {
    let rest = bytes
        .strip_prefix(MAGIC)
        .ok_or_else(|| anyhow::anyhow!("{DOMAIN} bad magic"))?;
    let (&ver, rest) = rest
        .split_first()
        .ok_or_else(|| anyhow::anyhow!("{DOMAIN} truncated"))?;
    if ver != VERSION {
        bail!("{DOMAIN} unsupported version {ver} (base={SAVE_DOMAIN})");
    }
    let (count, mut rest) = rest
        .split_first_chunk::<4>()
        .ok_or_else(|| anyhow::anyhow!("{DOMAIN} truncated"))?;
    let count = u32::from_le_bytes(*count) as usize;
    let mut casts = BTreeMap::new();
    for _ in 0..count {
        let (player, tail) = rest
            .split_first_chunk::<8>()
            .ok_or_else(|| anyhow::anyhow!("{DOMAIN} truncated"))?;
        let (bite, tail) = tail
            .split_first_chunk::<8>()
            .ok_or_else(|| anyhow::anyhow!("{DOMAIN} truncated"))?;
        let (&told, tail) = tail
            .split_first()
            .ok_or_else(|| anyhow::anyhow!("{DOMAIN} truncated"))?;
        ensure!(told <= 1, "{DOMAIN} invalid told flag");
        casts.insert(
            u64::from_le_bytes(*player),
            Cast {
                line: Line {
                    bite_at_ms: u64::from_le_bytes(*bite),
                },
                told: told == 1,
            },
        );
        rest = tail;
    }
    ensure!(rest.is_empty(), "{DOMAIN} trailing bytes");
    Ok(casts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_casts_round_trip_and_reject_corrupt_bytes() {
        let mut casts = BTreeMap::new();
        casts.insert(
            7,
            Cast {
                line: Line { bite_at_ms: 12_345 },
                told: true,
            },
        );
        casts.insert(
            9,
            Cast {
                line: Line { bite_at_ms: 99_000 },
                told: false,
            },
        );
        let bytes = encode(&casts);
        assert_eq!(decode(&bytes).unwrap(), casts);
        assert!(decode(&bytes[..bytes.len() - 1]).is_err());
        let mut bad_told = bytes.clone();
        *bad_told.last_mut().unwrap() = 2;
        assert!(decode(&bad_told).is_err());
        let mut extra = bytes;
        extra.push(0);
        assert!(decode(&extra).is_err());
    }
}
