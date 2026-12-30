//! 坐骑与载具多乘员状态、驯服属性与商队名单的紧凑二进制编解码与校验。

use crate::sky_aqua_mount::{SkyGliderState, TideShellState};
use crate::vessel_roster::{
    CaravanRoster, MountSpecies, OccupantRole, PackBeastState, SteedTraits, VesselRoster,
};
use mw_coord::Coord;

mod enums;
mod validate;
mod wire;

pub use validate::validate_mount_snapshot;

/// 坐骑载具快照魔数（`MWMC`）。
pub const MOUNT_CODEC_MAGIC: [u8; 4] = *b"MWMC";
/// 坐骑载具快照版本号。
pub const MOUNT_CODEC_VERSION: u8 = 1;
const HEADER_LEN: usize = 8;
const CRC_LEN: usize = 4;

/// 编解码错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountCodecError {
    /// 字节长度不足。
    TooShort,
    /// 魔数不匹配。
    BadMagic([u8; 4]),
    /// 不支持的版本号。
    UnsupportedVersion(u8),
    /// 未知记录类型标签。
    UnknownTag(u8),
    /// 负载长度字段与实际不符。
    LengthMismatch {
        /// 头部声明长度。
        expected: usize,
        /// 实际可读长度。
        actual: usize,
    },
    /// 校验和后存在多余字节。
    TrailingBytes(usize),
    /// CRC32 校验失败。
    ChecksumMismatch {
        /// 报文中存储的校验值。
        expected: u32,
        /// 计算得到的校验值。
        actual: u32,
    },
    /// 枚举字节非法。
    InvalidEnumValue {
        /// 字段名。
        field: &'static str,
        /// 原始字节值。
        value: u8,
    },
    /// 语义校验未通过。
    ValidationFailed(MountValidationError),
}

/// 语义校验错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountValidationError {
    /// 骏马生命值超出 `15..=30`。
    SteedHpOutOfRange(u16),
    /// 骏马速度超出 `4500..=14500`。
    SteedSpeedOutOfRange(u32),
    /// 骏马跳跃力超出 `4000..=10000`。
    SteedJumpOutOfRange(u32),
    /// 驮兽力量超出 `1..=5`。
    PackStrengthOutOfRange(u8),
    /// 箱船已占格数超出上限。
    CargoTooLarge(usize),
    /// 乘员或跟随者编号重复。
    DuplicateOccupant(u64),
    /// 当前载具不支持该乘员角色。
    RoleNotAllowed(OccupantRole),
    /// 骑乘人数超出上限。
    TooManyRiders(usize),
    /// 未装备挽具却存在浮翼骑手。
    GliderRiderWithoutHarness,
    /// 未驯服却指定了主人编号。
    InvalidTameOwner,
    /// 商队跟随数超出 `10`。
    TooManyCaravanFollowers(usize),
    /// 商队领队出现在跟随列表中。
    CaravanSelfFollow(u64),
    /// 当前氧气超出最大氧气。
    OxygenExceedsMax {
        /// 当前氧气（毫秒）。
        current_ms: u32,
        /// 最大氧气（毫秒）。
        max_ms: u32,
    },
    /// 冲刺蓄力超出上限。
    ChargeExceedsMax(u32),
    /// 冲刺冷却超出上限。
    CooldownExceedsMax(u32),
}

/// 多乘员船只与拴绳快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VesselSnapshot {
    /// 乘员与拴绳表。
    pub roster: VesselRoster,
    /// 世界坐标（64 位 `Coord`，毫米）。
    pub pos_mm: [Coord; 3],
    /// 已占用货箱格数（非箱船须为 `0`）。
    pub occupied_cargo_slots: u8,
}

/// 陆地与熔岩坐骑的驯服、遗传及骑乘快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TameProfile {
    /// 坐骑种类。
    pub species: MountSpecies,
    /// 是否已驯服。
    pub tamed: bool,
    /// 主人实体编号（未驯服须为 `None`）。
    pub owner_id: Option<u64>,
    /// 是否已装配鞍具。
    pub saddled: bool,
    /// 护甲阶数。
    pub armor_tier: u8,
    /// 可选骏马遗传属性。
    pub steed_traits: Option<SteedTraits>,
    /// 可选驮兽配置。
    pub pack_beast: Option<PackBeastState>,
    /// 世界坐标（64 位 `Coord`，毫米）。
    pub pos_mm: [Coord; 3],
    /// 当前骑乘者编号列表。
    pub riders: Vec<u64>,
}

/// 水下鹦鹉螺快照（含氧气状态与世界坐标）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellSnapshot {
    /// 鹦鹉螺状态。
    pub state: TideShellState,
    /// 当前氧气（毫秒）。
    pub oxygen_ms: u32,
    /// 满格氧气（毫秒）。
    pub oxygen_max_ms: u32,
    /// 世界坐标（64 位 `Coord`，毫米）。
    pub pos_mm: [Coord; 3],
}

/// 统一坐骑/载具持久化快照记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MountSnapshotRecord {
    /// 船只与箱船。
    Vessel(VesselSnapshot),
    /// 陆地/熔岩坐骑与驯服属性。
    TamedMount(TameProfile),
    /// 高空协作浮翼坐骑。
    SkyGlider(SkyGliderState),
    /// 水下鹦鹉螺坐骑。
    TideShell(ShellSnapshot),
    /// 驮兽商队名单。
    Caravan(CaravanRoster),
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// 将记录编码为带魔数、版本与 CRC32 的紧凑小端字节序列。
pub fn encode_mount_snapshot(rec: &MountSnapshotRecord) -> Result<Vec<u8>, MountValidationError> {
    validate_mount_snapshot(rec)?;
    let mut payload = Vec::new();
    let tag = wire::write_record(rec, &mut payload);
    let mut out = Vec::with_capacity(HEADER_LEN + payload.len() + CRC_LEN);
    out.extend_from_slice(&MOUNT_CODEC_MAGIC);
    out.push(MOUNT_CODEC_VERSION);
    out.push(tag);
    out.extend_from_slice(&(payload.len() as u16).to_le_bytes());
    out.extend_from_slice(&payload);
    let sum = crc32(&out);
    out.extend_from_slice(&sum.to_le_bytes());
    Ok(out)
}

/// 从字节序列解码并校验坐骑/载具快照记录。
pub fn decode_mount_snapshot(bytes: &[u8]) -> Result<MountSnapshotRecord, MountCodecError> {
    if bytes.len() < HEADER_LEN + CRC_LEN {
        return Err(MountCodecError::TooShort);
    }
    let magic: [u8; 4] = bytes[0..4].try_into().unwrap();
    if magic != MOUNT_CODEC_MAGIC {
        return Err(MountCodecError::BadMagic(magic));
    }
    if bytes[4] != MOUNT_CODEC_VERSION {
        return Err(MountCodecError::UnsupportedVersion(bytes[4]));
    }
    let tag = bytes[5];
    let payload_len = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
    let frame_end = HEADER_LEN + payload_len;
    if bytes.len() < frame_end + CRC_LEN {
        return Err(MountCodecError::LengthMismatch {
            expected: payload_len,
            actual: bytes.len().saturating_sub(HEADER_LEN + CRC_LEN),
        });
    }
    if bytes.len() > frame_end + CRC_LEN {
        return Err(MountCodecError::TrailingBytes(
            bytes.len() - (frame_end + CRC_LEN),
        ));
    }
    let expected = u32::from_le_bytes(bytes[frame_end..frame_end + CRC_LEN].try_into().unwrap());
    let actual = crc32(&bytes[..frame_end]);
    if expected != actual {
        return Err(MountCodecError::ChecksumMismatch { expected, actual });
    }
    let rec = wire::read_record(tag, &bytes[HEADER_LEN..frame_end])?;
    validate_mount_snapshot(&rec).map_err(MountCodecError::ValidationFailed)?;
    Ok(rec)
}
