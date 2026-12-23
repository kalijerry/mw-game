//! Versioned actor down-state snapshot codec (`actor_down` sub-query on `MWE1/K`).
//!
//! Keeps `MWA2`/`MWA3` and `MWE1/H` byte-for-byte compatible while replicating
//! the set of currently knocked-down actor identifiers for authorized observers.

use crate::WireError;

/// Current wire version for the actor down-state payload.
pub const ACTOR_DOWN_VERSION: u16 = 1;
/// Hard cap on entries per reply so untrusted lengths cannot allocate unbounded memory.
pub const MAX_ACTOR_DOWN_ENTRIES: usize = 65_536;
/// Fixed byte size of the header (`version: u16` + `count: u32`).
const HEADER_BYTES: usize = 6;
/// Fixed byte size of one entry (`id: u64`).
const ENTRY_BYTES: usize = 8;

/// Encodes knocked-down actor `ids` in canonical little-endian format with [`ACTOR_DOWN_VERSION`].
pub fn encode_actor_downs(ids: &[u64]) -> Result<Vec<u8>, WireError> {
    if ids.len() > MAX_ACTOR_DOWN_ENTRIES {
        return Err(WireError::TooLarge(ids.len()));
    }
    let mut out = Vec::with_capacity(HEADER_BYTES + ids.len() * ENTRY_BYTES);
    out.extend_from_slice(&ACTOR_DOWN_VERSION.to_le_bytes());
    out.extend_from_slice(&(ids.len() as u32).to_le_bytes());
    for &id in ids {
        out.extend_from_slice(&id.to_le_bytes());
    }
    Ok(out)
}

/// Decodes a versioned actor down-state payload, rejecting version mismatches,
/// truncation, oversized counts, and trailing bytes.
pub fn decode_actor_downs(bytes: &[u8]) -> Result<Vec<u64>, WireError> {
    let head = bytes.get(..HEADER_BYTES).ok_or(WireError::Truncated)?;
    let version = u16::from_le_bytes([head[0], head[1]]);
    if version != ACTOR_DOWN_VERSION {
        return Err(WireError::BadVersion(version));
    }
    let count = u32::from_le_bytes([head[2], head[3], head[4], head[5]]) as usize;
    if count > MAX_ACTOR_DOWN_ENTRIES {
        return Err(WireError::TooLarge(count));
    }
    let expected = HEADER_BYTES
        .checked_add(
            count
                .checked_mul(ENTRY_BYTES)
                .ok_or(WireError::TooLarge(count))?,
        )
        .ok_or(WireError::TooLarge(count))?;
    if bytes.len() < expected {
        return Err(WireError::Truncated);
    }
    if bytes.len() > expected {
        return Err(WireError::TooLarge(bytes.len()));
    }
    let mut out = Vec::with_capacity(count);
    let mut offset = HEADER_BYTES;
    for _ in 0..count {
        let id = u64::from_le_bytes(bytes[offset..offset + 8].try_into().expect("8 bytes"));
        out.push(id);
        offset += ENTRY_BYTES;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_empty_and_populated_ids() {
        let empty = encode_actor_downs(&[]).unwrap();
        assert_eq!(decode_actor_downs(&empty).unwrap(), Vec::<u64>::new());

        let ids = vec![1, 42, u64::MAX];
        let encoded = encode_actor_downs(&ids).unwrap();
        assert_eq!(decode_actor_downs(&encoded).unwrap(), ids);
    }

    #[test]
    fn rejects_bad_version_truncation_and_trailing_bytes() {
        let mut bad_ver = encode_actor_downs(&[7]).unwrap();
        bad_ver[0] = 2;
        assert_eq!(decode_actor_downs(&bad_ver), Err(WireError::BadVersion(2)));

        let mut short = encode_actor_downs(&[7]).unwrap();
        short.pop();
        assert_eq!(decode_actor_downs(&short), Err(WireError::Truncated));

        let mut extra = encode_actor_downs(&[7]).unwrap();
        extra.push(0);
        assert!(matches!(
            decode_actor_downs(&extra),
            Err(WireError::TooLarge(_))
        ));

        let mut huge = vec![0u8; HEADER_BYTES];
        huge[..2].copy_from_slice(&ACTOR_DOWN_VERSION.to_le_bytes());
        huge[2..6].copy_from_slice(&(MAX_ACTOR_DOWN_ENTRIES as u32 + 1).to_le_bytes());
        assert!(matches!(
            decode_actor_downs(&huge),
            Err(WireError::TooLarge(_))
        ));
    }
}
