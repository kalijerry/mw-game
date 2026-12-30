//! `MWCR` v1 字节读取、分区解码与 CRC32 校验辅助。

use std::collections::BTreeMap;

use crate::cinder_barter::{FloatwingHatchState, FLOATWING_TOTAL_HATCH_TICKS};
use crate::cinder_codec::{dim_key, CinderCodecError, CinderPlayerRecord, DimKey};
use crate::cinder_portal_net::{is_valid_portal_size, PortalAxis, PortalFrame};
use crate::cinder_travel::{LodestoneBinding, RespawnAnchorState, TravelDimension};
use crate::coords::{BlockPos, Coord};

pub(crate) fn encode_portals(out: &mut Vec<u8>, map: &BTreeMap<(DimKey, BlockPos), PortalFrame>) {
    out.extend_from_slice(&(map.len() as u32).to_le_bytes());
    for (&(dk, anchor), &frame) in map {
        put_dim_key(out, dk);
        put_pos(out, anchor);
        put_pos(out, frame.origin);
        out.push(match frame.axis {
            PortalAxis::X => 0,
            PortalAxis::Z => 1,
        });
        mw_coord::put(out, frame.outer_width);
        mw_coord::put(out, frame.outer_height);
    }
}

pub(crate) fn encode_anchors(
    out: &mut Vec<u8>,
    map: &BTreeMap<(DimKey, BlockPos), RespawnAnchorState>,
) {
    out.extend_from_slice(&(map.len() as u32).to_le_bytes());
    for (&(dk, pos), &state) in map {
        put_dim_key(out, dk);
        put_pos(out, pos);
        out.push(state.charge());
    }
}

pub(crate) fn encode_floatwings(
    out: &mut Vec<u8>,
    map: &BTreeMap<(DimKey, BlockPos), FloatwingHatchState>,
) {
    out.extend_from_slice(&(map.len() as u32).to_le_bytes());
    for (&(dk, pos), &state) in map {
        put_dim_key(out, dk);
        put_pos(out, pos);
        out.extend_from_slice(&state.total_ticks().to_le_bytes());
    }
}

pub(crate) fn encode_players(out: &mut Vec<u8>, map: &BTreeMap<u64, CinderPlayerRecord>) {
    out.extend_from_slice(&(map.len() as u32).to_le_bytes());
    for p in map.values() {
        out.extend_from_slice(&p.player_id.to_le_bytes());
        match p.spawn_anchor {
            Some((pos, state)) => {
                out.push(1);
                put_pos(out, pos);
                out.push(state.charge());
            }
            None => out.push(0),
        }
        match p.lodestone {
            Some(b) => {
                out.push(1);
                put_dim_key(out, dim_key(b.dimension));
                put_pos(out, b.target);
            }
            None => out.push(0),
        }
        out.extend_from_slice(&p.barter_seed.to_le_bytes());
        out.extend_from_slice(&p.barter_next_roll.to_le_bytes());
        out.push(u8::from(p.barter_provoked));
    }
}

pub(crate) fn decode_portals(
    r: &mut Reader<'_>,
    map: &mut BTreeMap<(DimKey, BlockPos), PortalFrame>,
) -> Result<(), CinderCodecError> {
    let count = r.u32()? as usize;
    let mut prev: Option<(DimKey, BlockPos)> = None;
    for _ in 0..count {
        let key = (r.dim_key()?, r.pos()?);
        check_order(&mut prev, key)?;
        let origin = r.pos()?;
        let axis = match r.u8()? {
            0 => PortalAxis::X,
            1 => PortalAxis::Z,
            other => return Err(CinderCodecError::InvalidPortalAxis(other)),
        };
        let outer_width = r.coord()?;
        let outer_height = r.coord()?;
        if !is_valid_portal_size(outer_width, outer_height) {
            return Err(CinderCodecError::InvalidPortalSize(
                outer_width,
                outer_height,
            ));
        }
        let frame = PortalFrame {
            origin,
            axis,
            outer_width,
            outer_height,
        };
        if frame.checked_anchor() != Some(key.1) {
            return Err(CinderCodecError::InvalidCoord);
        }
        map.insert(key, frame);
    }
    Ok(())
}

pub(crate) fn decode_anchors(
    r: &mut Reader<'_>,
    map: &mut BTreeMap<(DimKey, BlockPos), RespawnAnchorState>,
) -> Result<(), CinderCodecError> {
    let count = r.u32()? as usize;
    let mut prev: Option<(DimKey, BlockPos)> = None;
    for _ in 0..count {
        let key = (r.dim_key()?, r.pos()?);
        check_order(&mut prev, key)?;
        map.insert(key, r.anchor()?);
    }
    Ok(())
}

pub(crate) fn decode_floatwings(
    r: &mut Reader<'_>,
    map: &mut BTreeMap<(DimKey, BlockPos), FloatwingHatchState>,
) -> Result<(), CinderCodecError> {
    let count = r.u32()? as usize;
    let mut prev: Option<(DimKey, BlockPos)> = None;
    for _ in 0..count {
        let key = (r.dim_key()?, r.pos()?);
        check_order(&mut prev, key)?;
        let ticks = r.u64()?;
        if ticks > FLOATWING_TOTAL_HATCH_TICKS {
            return Err(CinderCodecError::InvalidFloatwingTicks(ticks));
        }
        let mut state = FloatwingHatchState::new();
        let _ = state.step(true, ticks);
        map.insert(key, state);
    }
    Ok(())
}

pub(crate) fn decode_players(
    r: &mut Reader<'_>,
    map: &mut BTreeMap<u64, CinderPlayerRecord>,
) -> Result<(), CinderCodecError> {
    let count = r.u32()? as usize;
    let mut prev: Option<u64> = None;
    for _ in 0..count {
        let player_id = r.u64()?;
        check_order(&mut prev, player_id)?;
        let spawn_anchor = if r.bool()? {
            Some((r.pos()?, r.anchor()?))
        } else {
            None
        };
        let lodestone = if r.bool()? {
            let dk = r.dim_key()?;
            let dimension = match dk {
                (0, 0) => TravelDimension::Overworld,
                (1, 0) => TravelDimension::CinderRift,
                (2, id) => TravelDimension::Other(id),
                _ => return Err(CinderCodecError::InvalidDimensionTag(dk.0)),
            };
            Some(LodestoneBinding::new(dimension, r.pos()?))
        } else {
            None
        };
        let barter_seed = r.u64()?;
        let barter_next_roll = r.u64()?;
        let barter_provoked = r.bool()?;
        map.insert(
            player_id,
            CinderPlayerRecord {
                player_id,
                spawn_anchor,
                lodestone,
                barter_seed,
                barter_next_roll,
                barter_provoked,
            },
        );
    }
    Ok(())
}

fn check_order<T: Ord + Copy>(prev: &mut Option<T>, key: T) -> Result<(), CinderCodecError> {
    if let Some(p) = *prev {
        if key == p {
            return Err(CinderCodecError::DuplicateKey);
        }
        if key < p {
            return Err(CinderCodecError::NonCanonicalOrder);
        }
    }
    *prev = Some(key);
    Ok(())
}

pub(crate) fn put_dim_key(out: &mut Vec<u8>, dk: DimKey) {
    out.push(dk.0);
    if dk.0 == 2 {
        out.extend_from_slice(&dk.1.to_le_bytes());
    }
}

pub(crate) fn put_pos(out: &mut Vec<u8>, pos: BlockPos) {
    mw_coord::put3(out, [pos.x, pos.y, pos.z]);
}

pub(crate) fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ ((crc & 1).wrapping_neg() & 0xedb8_8320);
        }
    }
    !crc
}

pub(crate) struct Reader<'a>(pub(crate) &'a [u8]);

impl<'a> Reader<'a> {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], CinderCodecError> {
        let Some((head, tail)) = self.0.split_at_checked(n) else {
            return Err(CinderCodecError::Truncated);
        };
        self.0 = tail;
        Ok(head)
    }
    fn u8(&mut self) -> Result<u8, CinderCodecError> {
        Ok(self.take(1)?[0])
    }
    fn bool(&mut self) -> Result<bool, CinderCodecError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(CinderCodecError::InvalidBool(other)),
        }
    }
    fn u16(&mut self) -> Result<u16, CinderCodecError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, CinderCodecError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn u64(&mut self) -> Result<u64, CinderCodecError> {
        let b: [u8; 8] = self.take(8)?.try_into().expect("8 bytes");
        Ok(u64::from_le_bytes(b))
    }
    fn coord(&mut self) -> Result<Coord, CinderCodecError> {
        mw_coord::take(&mut self.0).map_err(|_| CinderCodecError::InvalidCoord)
    }
    fn pos(&mut self) -> Result<BlockPos, CinderCodecError> {
        let [x, y, z] = mw_coord::take3(&mut self.0).map_err(|_| CinderCodecError::InvalidCoord)?;
        Ok(BlockPos::new(x, y, z))
    }
    fn dim_key(&mut self) -> Result<DimKey, CinderCodecError> {
        match self.u8()? {
            0 => Ok((0, 0)),
            1 => Ok((1, 0)),
            2 => Ok((2, self.u16()?)),
            other => Err(CinderCodecError::InvalidDimensionTag(other)),
        }
    }
    fn anchor(&mut self) -> Result<RespawnAnchorState, CinderCodecError> {
        let c = self.u8()?;
        RespawnAnchorState::with_charge(c).ok_or(CinderCodecError::InvalidAnchorCharge(c))
    }
}
