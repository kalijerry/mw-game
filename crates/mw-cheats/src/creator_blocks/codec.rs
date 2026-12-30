//! 创作方块（指令块 / 结构块 / 拼图块）配置快照的确定性二进制编解码。
//!
//! 帧格式（小端序）：`b"MWCB"` (4 B) + `version: u8` (`1`) + `tag: u8` + payload + `crc32: u32`。
//! 仅依赖标准库与 `mw_coord::Coord`（64 位），不做文件系统、网络或墙钟 I/O。

use super::codec_wire::{
    command_kind_code, command_kind_from_code, crc32_ieee as compute_crc32, facing_code,
    facing_from_code, structure_mirror_code, structure_mirror_from_code, structure_mode_code,
    structure_mode_from_code, structure_rotation_code, structure_rotation_from_code, write_str,
    Cursor,
};
use super::{
    CommandBlockState, CreatorBlockError, JigsawConfig, StructureBlockConfig, MAX_INTEGRITY_BP,
};
use mw_coord::Coord;
use std::fmt;

pub use super::codec_wire::crc32_ieee;

/// 快照二进制魔数。
pub const SNAPSHOT_MAGIC: [u8; 4] = *b"MWCB";
/// 当前快照二进制版本号。
pub const SNAPSHOT_VERSION: u8 = 1;
/// 单个字符串字段允许的最大字节数（64 KiB）。
pub const MAX_CODEC_STRING_LEN: usize = 65_536;
/// 单个快照帧允许的最大总字节数（256 KiB）。
pub const MAX_SNAPSHOT_BYTES: usize = 262_144;

const TAG_COMMAND: u8 = 1;
const TAG_STRUCTURE: u8 = 2;
const TAG_JIGSAW: u8 = 3;
const HEADER_LEN: usize = 6;
const TRAILER_LEN: usize = 4;

/// 创作方块配置快照联合体。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CreatorBlockSnapshot {
    /// 指令方块配置与边沿触发状态。
    Command(CommandBlockState),
    /// 结构方块配置。
    Structure(StructureBlockConfig),
    /// 拼图方块接口配置。
    Jigsaw(JigsawConfig),
}

/// 创作方块快照编解码错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnapshotCodecError {
    /// 帧长度过短，无法容纳头部与校验尾。
    TooShort,
    /// 帧长度超过 [`MAX_SNAPSHOT_BYTES`]。
    FrameTooLarge(usize),
    /// 魔数不是 [`SNAPSHOT_MAGIC`]。
    BadMagic([u8; 4]),
    /// 不支持的版本号。
    UnsupportedVersion(u8),
    /// CRC32 校验和不匹配。
    ChecksumMismatch {
        /// 帧尾记录的校验和。
        expected: u32,
        /// 实际计算的校验和。
        actual: u32,
    },
    /// 未知快照类型标记。
    UnknownTag(u8),
    /// 数据在字段读取前提前结束。
    UnexpectedEof,
    /// 校验尾之后存在多余字节。
    TrailingBytes(usize),
    /// 枚举字段取值非法。
    InvalidEnum(&'static str, u8),
    /// 保留标志位被置位。
    InvalidFlags(&'static str, u8),
    /// 字符串长度超过 [`MAX_CODEC_STRING_LEN`]。
    StringTooLong(usize),
    /// 字符串不是有效 UTF-8。
    InvalidUtf8,
    /// 结构完整性万分比超出 `0..=10000`。
    InvalidIntegrity(u16),
    /// 结构尺寸含有负值。
    NegativeSize([Coord; 3]),
    /// 拼图方块字段校验失败。
    InvalidJigsawField(&'static str),
}

impl fmt::Display for SnapshotCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort => write!(f, "snapshot frame too short"),
            Self::FrameTooLarge(n) => write!(f, "snapshot frame too large: {n} bytes"),
            Self::BadMagic(m) => write!(f, "invalid snapshot magic: {m:?}"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported snapshot version: {v}"),
            Self::ChecksumMismatch { expected, actual } => write!(
                f,
                "snapshot crc32 mismatch: expected {expected:#010x}, got {actual:#010x}"
            ),
            Self::UnknownTag(t) => write!(f, "unknown snapshot tag: {t}"),
            Self::UnexpectedEof => write!(f, "unexpected end of snapshot payload"),
            Self::TrailingBytes(n) => write!(f, "unexpected {n} trailing bytes in snapshot"),
            Self::InvalidEnum(name, v) => write!(f, "invalid enum value for {name}: {v}"),
            Self::InvalidFlags(name, v) => {
                write!(f, "invalid reserved flag bits for {name}: {v:#x}")
            }
            Self::StringTooLong(n) => write!(f, "string field exceeds max length: {n}"),
            Self::InvalidUtf8 => write!(f, "string field is not valid utf-8"),
            Self::InvalidIntegrity(v) => write!(f, "integrity_bp out of range: {v}"),
            Self::NegativeSize(s) => write!(f, "structure size cannot be negative: {s:?}"),
            Self::InvalidJigsawField(field) => write!(f, "invalid jigsaw field: {field}"),
        }
    }
}

impl std::error::Error for SnapshotCodecError {}

/// 将创作方块快照确定性编码为带 CRC32 的小端二进制帧。
pub fn encode_snapshot(snapshot: &CreatorBlockSnapshot) -> Result<Vec<u8>, SnapshotCodecError> {
    let mut out = Vec::with_capacity(64);
    out.extend_from_slice(&SNAPSHOT_MAGIC);
    out.push(SNAPSHOT_VERSION);
    match snapshot {
        CreatorBlockSnapshot::Command(cmd) => {
            out.push(TAG_COMMAND);
            encode_command(&mut out, cmd)?;
        }
        CreatorBlockSnapshot::Structure(st) => {
            out.push(TAG_STRUCTURE);
            encode_structure(&mut out, st)?;
        }
        CreatorBlockSnapshot::Jigsaw(jg) => {
            out.push(TAG_JIGSAW);
            encode_jigsaw(&mut out, jg)?;
        }
    }
    let crc = compute_crc32(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    if out.len() > MAX_SNAPSHOT_BYTES {
        return Err(SnapshotCodecError::FrameTooLarge(out.len()));
    }
    Ok(out)
}

/// 从带 CRC32 的小端二进制帧解码创作方块快照。
pub fn decode_snapshot(bytes: &[u8]) -> Result<CreatorBlockSnapshot, SnapshotCodecError> {
    if bytes.len() < HEADER_LEN + TRAILER_LEN {
        return Err(SnapshotCodecError::TooShort);
    }
    if bytes.len() > MAX_SNAPSHOT_BYTES {
        return Err(SnapshotCodecError::FrameTooLarge(bytes.len()));
    }
    let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if magic != SNAPSHOT_MAGIC {
        return Err(SnapshotCodecError::BadMagic(magic));
    }
    if bytes[4] != SNAPSHOT_VERSION {
        return Err(SnapshotCodecError::UnsupportedVersion(bytes[4]));
    }
    let body_end = bytes.len() - TRAILER_LEN;
    let expected = u32::from_le_bytes([
        bytes[body_end],
        bytes[body_end + 1],
        bytes[body_end + 2],
        bytes[body_end + 3],
    ]);
    let actual = compute_crc32(&bytes[..body_end]);
    if expected != actual {
        return Err(SnapshotCodecError::ChecksumMismatch { expected, actual });
    }
    let mut cur = Cursor::new(&bytes[HEADER_LEN..body_end]);
    let snapshot = match bytes[5] {
        TAG_COMMAND => CreatorBlockSnapshot::Command(decode_command(&mut cur)?),
        TAG_STRUCTURE => CreatorBlockSnapshot::Structure(decode_structure(&mut cur)?),
        TAG_JIGSAW => CreatorBlockSnapshot::Jigsaw(decode_jigsaw(&mut cur)?),
        other => return Err(SnapshotCodecError::UnknownTag(other)),
    };
    if cur.remaining() != 0 {
        return Err(SnapshotCodecError::TrailingBytes(cur.remaining()));
    }
    Ok(snapshot)
}

fn encode_command(out: &mut Vec<u8>, cmd: &CommandBlockState) -> Result<(), SnapshotCodecError> {
    out.push(command_kind_code(cmd.kind));
    let flags = u8::from(cmd.conditional)
        | (u8::from(cmd.always_active) << 1)
        | (u8::from(cmd.last_signal) << 2)
        | (u8::from(cmd.last_success) << 3);
    out.push(flags);
    out.extend_from_slice(&cmd.success_count.to_le_bytes());
    write_str(out, &cmd.command)
}

fn decode_command(cur: &mut Cursor<'_>) -> Result<CommandBlockState, SnapshotCodecError> {
    let kind = command_kind_from_code(cur.read_u8()?)?;
    let flags = cur.read_u8()?;
    if flags & !0x0f != 0 {
        return Err(SnapshotCodecError::InvalidFlags("command", flags));
    }
    let success_count = cur.read_u32()?;
    let command = cur.read_str()?;
    Ok(CommandBlockState {
        kind,
        conditional: flags & (1 << 0) != 0,
        always_active: flags & (1 << 1) != 0,
        command,
        last_signal: flags & (1 << 2) != 0,
        last_success: flags & (1 << 3) != 0,
        success_count,
    })
}

fn encode_structure(
    out: &mut Vec<u8>,
    st: &StructureBlockConfig,
) -> Result<(), SnapshotCodecError> {
    if st.integrity_bp > MAX_INTEGRITY_BP {
        return Err(SnapshotCodecError::InvalidIntegrity(st.integrity_bp));
    }
    if st.size[0] < 0 || st.size[1] < 0 || st.size[2] < 0 {
        return Err(SnapshotCodecError::NegativeSize(st.size));
    }
    out.push(structure_mode_code(st.mode));
    out.push(structure_rotation_code(st.rotation));
    out.push(structure_mirror_code(st.mirror));
    let flags = u8::from(st.include_entities) | (u8::from(st.show_bounding_box) << 1);
    out.push(flags);
    out.extend_from_slice(&st.integrity_bp.to_le_bytes());
    out.extend_from_slice(&st.seed.to_le_bytes());
    for axis in st.offset {
        out.extend_from_slice(&axis.to_le_bytes());
    }
    for axis in st.size {
        out.extend_from_slice(&axis.to_le_bytes());
    }
    write_str(out, &st.name)?;
    write_str(out, &st.metadata)
}

fn decode_structure(cur: &mut Cursor<'_>) -> Result<StructureBlockConfig, SnapshotCodecError> {
    let mode = structure_mode_from_code(cur.read_u8()?)?;
    let rotation = structure_rotation_from_code(cur.read_u8()?)?;
    let mirror = structure_mirror_from_code(cur.read_u8()?)?;
    let flags = cur.read_u8()?;
    if flags & !0x03 != 0 {
        return Err(SnapshotCodecError::InvalidFlags("structure", flags));
    }
    let integrity_bp = cur.read_u16()?;
    if integrity_bp > MAX_INTEGRITY_BP {
        return Err(SnapshotCodecError::InvalidIntegrity(integrity_bp));
    }
    let seed = cur.read_u64()?;
    let offset = [cur.read_coord()?, cur.read_coord()?, cur.read_coord()?];
    let size = [cur.read_coord()?, cur.read_coord()?, cur.read_coord()?];
    if size[0] < 0 || size[1] < 0 || size[2] < 0 {
        return Err(SnapshotCodecError::NegativeSize(size));
    }
    let name = cur.read_str()?;
    let metadata = cur.read_str()?;
    Ok(StructureBlockConfig {
        name,
        mode,
        offset,
        size,
        rotation,
        mirror,
        integrity_bp,
        seed,
        metadata,
        include_entities: flags & (1 << 0) != 0,
        show_bounding_box: flags & (1 << 1) != 0,
    })
}

fn encode_jigsaw(out: &mut Vec<u8>, jg: &JigsawConfig) -> Result<(), SnapshotCodecError> {
    map_jigsaw_err(jg.validate())?;
    out.push(facing_code(jg.facing));
    write_str(out, &jg.target_pool)?;
    write_str(out, &jg.name)?;
    write_str(out, &jg.target_name)?;
    write_str(out, &jg.final_state)
}

fn decode_jigsaw(cur: &mut Cursor<'_>) -> Result<JigsawConfig, SnapshotCodecError> {
    let facing = facing_from_code(cur.read_u8()?)?;
    let config = JigsawConfig {
        target_pool: cur.read_str()?,
        name: cur.read_str()?,
        target_name: cur.read_str()?,
        final_state: cur.read_str()?,
        facing,
    };
    map_jigsaw_err(config.validate())?;
    Ok(config)
}

fn map_jigsaw_err(res: Result<(), CreatorBlockError>) -> Result<(), SnapshotCodecError> {
    res.map_err(|e| match e {
        CreatorBlockError::InvalidJigsawField(f) => SnapshotCodecError::InvalidJigsawField(f),
        _ => SnapshotCodecError::InvalidJigsawField("unknown"),
    })
}
