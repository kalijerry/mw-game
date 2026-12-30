//! 创作方块快照二进制编解码的底层读写与校验辅助。

use super::codec::{SnapshotCodecError, MAX_CODEC_STRING_LEN};
use super::{BlockFacing, CommandBlockKind, StructureMirror, StructureMode, StructureRotation};
use mw_coord::Coord;

/// 标准 IEEE 802.3 CRC32（反射多项式 `0xEDB8_8320`）。
#[must_use]
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

pub(super) fn write_str(out: &mut Vec<u8>, s: &str) -> Result<(), SnapshotCodecError> {
    let len = s.len();
    if len > MAX_CODEC_STRING_LEN {
        return Err(SnapshotCodecError::StringTooLong(len));
    }
    let len_u32 = u32::try_from(len).map_err(|_| SnapshotCodecError::StringTooLong(len))?;
    out.extend_from_slice(&len_u32.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

pub(super) struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    pub(super) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    pub(super) fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], SnapshotCodecError> {
        if self.remaining() < len {
            return Err(SnapshotCodecError::UnexpectedEof);
        }
        let slice = &self.bytes[self.pos..self.pos + len];
        self.pos += len;
        Ok(slice)
    }

    pub(super) fn read_u8(&mut self) -> Result<u8, SnapshotCodecError> {
        Ok(self.take(1)?[0])
    }

    pub(super) fn read_u16(&mut self) -> Result<u16, SnapshotCodecError> {
        let s = self.take(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }

    pub(super) fn read_u32(&mut self) -> Result<u32, SnapshotCodecError> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    pub(super) fn read_u64(&mut self) -> Result<u64, SnapshotCodecError> {
        let s = self.take(8)?;
        Ok(u64::from_le_bytes([
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        ]))
    }

    pub(super) fn read_coord(&mut self) -> Result<Coord, SnapshotCodecError> {
        let s = self.take(8)?;
        Ok(Coord::from_le_bytes([
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        ]))
    }

    pub(super) fn read_str(&mut self) -> Result<String, SnapshotCodecError> {
        let len = self.read_u32()? as usize;
        if len > MAX_CODEC_STRING_LEN {
            return Err(SnapshotCodecError::StringTooLong(len));
        }
        let raw = self.take(len)?;
        std::str::from_utf8(raw)
            .map(str::to_owned)
            .map_err(|_| SnapshotCodecError::InvalidUtf8)
    }
}

pub(super) fn command_kind_code(kind: CommandBlockKind) -> u8 {
    match kind {
        CommandBlockKind::Impulse => 0,
        CommandBlockKind::Repeat => 1,
        CommandBlockKind::Chain => 2,
    }
}

pub(super) fn command_kind_from_code(v: u8) -> Result<CommandBlockKind, SnapshotCodecError> {
    match v {
        0 => Ok(CommandBlockKind::Impulse),
        1 => Ok(CommandBlockKind::Repeat),
        2 => Ok(CommandBlockKind::Chain),
        _ => Err(SnapshotCodecError::InvalidEnum("CommandBlockKind", v)),
    }
}

pub(super) fn structure_mode_code(mode: StructureMode) -> u8 {
    match mode {
        StructureMode::Save => 0,
        StructureMode::Load => 1,
        StructureMode::Corner => 2,
        StructureMode::Data => 3,
    }
}

pub(super) fn structure_mode_from_code(v: u8) -> Result<StructureMode, SnapshotCodecError> {
    match v {
        0 => Ok(StructureMode::Save),
        1 => Ok(StructureMode::Load),
        2 => Ok(StructureMode::Corner),
        3 => Ok(StructureMode::Data),
        _ => Err(SnapshotCodecError::InvalidEnum("StructureMode", v)),
    }
}

pub(super) fn structure_rotation_code(rot: StructureRotation) -> u8 {
    match rot {
        StructureRotation::None => 0,
        StructureRotation::Cw90 => 1,
        StructureRotation::Cw180 => 2,
        StructureRotation::Ccw90 => 3,
    }
}

pub(super) fn structure_rotation_from_code(v: u8) -> Result<StructureRotation, SnapshotCodecError> {
    match v {
        0 => Ok(StructureRotation::None),
        1 => Ok(StructureRotation::Cw90),
        2 => Ok(StructureRotation::Cw180),
        3 => Ok(StructureRotation::Ccw90),
        _ => Err(SnapshotCodecError::InvalidEnum("StructureRotation", v)),
    }
}

pub(super) fn structure_mirror_code(mirror: StructureMirror) -> u8 {
    match mirror {
        StructureMirror::None => 0,
        StructureMirror::LeftRight => 1,
        StructureMirror::FrontBack => 2,
    }
}

pub(super) fn structure_mirror_from_code(v: u8) -> Result<StructureMirror, SnapshotCodecError> {
    match v {
        0 => Ok(StructureMirror::None),
        1 => Ok(StructureMirror::LeftRight),
        2 => Ok(StructureMirror::FrontBack),
        _ => Err(SnapshotCodecError::InvalidEnum("StructureMirror", v)),
    }
}

pub(super) fn facing_code(facing: BlockFacing) -> u8 {
    match facing {
        BlockFacing::North => 0,
        BlockFacing::South => 1,
        BlockFacing::East => 2,
        BlockFacing::West => 3,
        BlockFacing::Up => 4,
        BlockFacing::Down => 5,
    }
}

pub(super) fn facing_from_code(v: u8) -> Result<BlockFacing, SnapshotCodecError> {
    match v {
        0 => Ok(BlockFacing::North),
        1 => Ok(BlockFacing::South),
        2 => Ok(BlockFacing::East),
        3 => Ok(BlockFacing::West),
        4 => Ok(BlockFacing::Up),
        5 => Ok(BlockFacing::Down),
        _ => Err(SnapshotCodecError::InvalidEnum("BlockFacing", v)),
    }
}
