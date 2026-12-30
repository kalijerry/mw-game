//! 服务端钓鱼抛竿状态的存档编解码。
//!
//! - v1（兼容旧档）：`MAGIC("MWSF") | VERSION(1) | count(u32 LE) | [player(u64) | bite_at_ms(u64) | told(u8)]*`
//! - v2（完整浮漂状态）：`MAGIC("MWSF") | VERSION(2) | count(u32 LE) | [entry]*`
//!
//! 域键为 `authority-fishing`；没有在抛的线时删除该域，避免旧线复活。

use crate::authority::fishing::Cast;
use anyhow::{bail, ensure, Result};
use mw_coord::Coord;
use mw_sandbox::fishing::{BobberState, Line, SAVE_DOMAIN};
use mw_save::StateStore;
use mw_world::{put_pos, take_pos, BlockPos};
use std::collections::BTreeMap;

/// 服务端抛竿状态域键。
pub(super) const DOMAIN: &str = "authority-fishing";
const MAGIC: &[u8; 4] = b"MWSF";
const VERSION_LEGACY: u8 = 1;
const VERSION_V2: u8 = 2;
const MAX_SAVED_CASTS: usize = 4_096;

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
    let mut out = Vec::with_capacity(9 + casts.len() * 88);
    out.extend_from_slice(MAGIC);
    out.push(VERSION_V2);
    out.extend_from_slice(&(casts.len() as u32).to_le_bytes());
    for (&player, cast) in casts {
        out.extend_from_slice(&player.to_le_bytes());
        out.extend_from_slice(&cast.line.bite_at_ms.to_le_bytes());
        out.push(u8::from(cast.told));
        out.push(cast.phase as u8);
        put_pos(
            &mut out,
            BlockPos::new(cast.bobber_mm[0], cast.bobber_mm[1], cast.bobber_mm[2]),
        );
        for v in cast.vel_mm_s {
            out.extend_from_slice(&v.to_le_bytes());
        }
        match cast.water {
            Some(w) => {
                out.push(1);
                put_pos(&mut out, w);
            }
            None => out.push(0),
        }
        out.extend_from_slice(&cast.cast_ms.to_le_bytes());
        out.extend_from_slice(&cast.trail_seed.to_le_bytes());
        out.push(u8::from(cast.open_water));
        out.push(cast.lure);
        out.push(cast.luck);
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
    let (count, mut rest) = rest
        .split_first_chunk::<4>()
        .ok_or_else(|| anyhow::anyhow!("{DOMAIN} truncated"))?;
    let count = u32::from_le_bytes(*count) as usize;
    ensure!(count <= MAX_SAVED_CASTS, "{DOMAIN} too many casts");
    let mut casts = BTreeMap::new();
    match ver {
        VERSION_LEGACY => {
            for _ in 0..count {
                let (player, tail) = take_u64(rest)?;
                let (bite, tail) = take_u64(tail)?;
                let (&told, tail) = tail
                    .split_first()
                    .ok_or_else(|| anyhow::anyhow!("{DOMAIN} truncated"))?;
                ensure!(told <= 1, "{DOMAIN} invalid told flag");
                casts.insert(player, Cast::legacy(Line { bite_at_ms: bite }, told == 1));
                rest = tail;
            }
        }
        VERSION_V2 => {
            for _ in 0..count {
                let (player, cast, tail) = decode_v2_entry(rest)?;
                casts.insert(player, cast);
                rest = tail;
            }
        }
        _ => bail!("{DOMAIN} unsupported version {ver} (base={SAVE_DOMAIN})"),
    }
    ensure!(rest.is_empty(), "{DOMAIN} trailing bytes");
    Ok(casts)
}

fn take_u64(bytes: &[u8]) -> Result<(u64, &[u8])> {
    let (chunk, rest) = bytes
        .split_first_chunk::<8>()
        .ok_or_else(|| anyhow::anyhow!("{DOMAIN} truncated"))?;
    Ok((u64::from_le_bytes(*chunk), rest))
}

fn decode_v2_entry(bytes: &[u8]) -> Result<(u64, Cast, &[u8])> {
    let (player, tail) = take_u64(bytes)?;
    let (bite, tail) = take_u64(tail)?;
    let (&[told, phase_raw], mut tail) = tail
        .split_first_chunk::<2>()
        .ok_or_else(|| anyhow::anyhow!("{DOMAIN} truncated"))?;
    ensure!(told <= 1, "{DOMAIN} invalid told flag");
    let phase = BobberState::from_u8(phase_raw)
        .ok_or_else(|| anyhow::anyhow!("{DOMAIN} invalid bobber phase"))?;
    let pos = take_pos(&mut tail).map_err(|e| anyhow::anyhow!("{DOMAIN} bad pos: {e}"))?;
    let (vel_bytes, tail) = tail
        .split_first_chunk::<12>()
        .ok_or_else(|| anyhow::anyhow!("{DOMAIN} truncated"))?;
    let vel_mm_s = [
        i32::from_le_bytes(vel_bytes[0..4].try_into().unwrap()),
        i32::from_le_bytes(vel_bytes[4..8].try_into().unwrap()),
        i32::from_le_bytes(vel_bytes[8..12].try_into().unwrap()),
    ];
    let (&has_water, mut tail) = tail
        .split_first()
        .ok_or_else(|| anyhow::anyhow!("{DOMAIN} truncated"))?;
    ensure!(has_water <= 1, "{DOMAIN} invalid water flag");
    let water = if has_water == 1 {
        Some(take_pos(&mut tail).map_err(|e| anyhow::anyhow!("{DOMAIN} bad water: {e}"))?)
    } else {
        None
    };
    let (cast_ms, tail) = take_u64(tail)?;
    let (trail_seed, tail) = take_u64(tail)?;
    let (&[open, lure, luck], tail) = tail
        .split_first_chunk::<3>()
        .ok_or_else(|| anyhow::anyhow!("{DOMAIN} truncated"))?;
    ensure!(
        open <= 1 && lure <= 3 && luck <= 3,
        "{DOMAIN} invalid flags"
    );
    let bobber_mm: [Coord; 3] = [pos.x, pos.y, pos.z];
    Ok((
        player,
        Cast {
            line: Line { bite_at_ms: bite },
            told: told == 1,
            water,
            bobber_mm,
            vel_mm_s,
            phase,
            cast_ms,
            trail_seed,
            open_water: open == 1,
            lure,
            luck,
        },
        tail,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_casts_round_trip_v2_and_decode_legacy_v1() {
        let mut casts = BTreeMap::new();
        casts.insert(
            7,
            Cast {
                line: Line { bite_at_ms: 12_345 },
                told: true,
                water: Some(BlockPos::new(12, 62, -9)),
                bobber_mm: [12_500, 62_900, -8_500],
                vel_mm_s: [0; 3],
                phase: BobberState::Biting,
                cast_ms: 2_000,
                trail_seed: 99,
                open_water: true,
                lure: 2,
                luck: 3,
            },
        );
        let bytes = encode(&casts);
        assert_eq!(decode(&bytes).unwrap(), casts);
        assert!(decode(&bytes[..bytes.len() - 1]).is_err());
        let mut extra = bytes;
        extra.push(0);
        assert!(decode(&extra).is_err());

        // Legacy v1 payload stays readable after upgrade.
        let mut legacy = Vec::new();
        legacy.extend_from_slice(MAGIC);
        legacy.push(VERSION_LEGACY);
        legacy.extend_from_slice(&1u32.to_le_bytes());
        legacy.extend_from_slice(&7u64.to_le_bytes());
        legacy.extend_from_slice(&55_000u64.to_le_bytes());
        legacy.push(0);
        let decoded = decode(&legacy).unwrap();
        assert_eq!(decoded[&7].line.bite_at_ms, 55_000);
        assert_eq!(decoded[&7].phase, BobberState::Floating);
    }
}
