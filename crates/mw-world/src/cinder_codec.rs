//! 炽隙维度跨维状态快照的确定性二进制编解码（`MWCR` v1，零新依赖，64 位 `Coord` + CRC32）。
//!
//! 覆盖传送门外框登记表、重生锚电量、干涸浮翼块孵化进度、玩家个人绑定磁石与以物易物游标；
//! 所有集合按规范顺序写出，解码时严格校验魔数、版本、CRC32、字段域、升序唯一性与尾部多余字节。

mod wire;

use std::collections::BTreeMap;
use std::fmt;

use crate::cinder_barter::FloatwingHatchState;
use crate::cinder_portal_net::{is_valid_portal_size, PortalEndpoint, PortalFrame};
use crate::cinder_travel::{LodestoneBinding, RespawnAnchorState, TravelDimension};
use crate::coords::{BlockPos, Coord};

use wire::{crc32, decode_anchors, decode_floatwings, decode_players, decode_portals, Reader};

/// 快照二进制魔数。
pub const CINDER_CODEC_MAGIC: [u8; 4] = *b"MWCR";
/// 快照格式当前版本号。
pub const CINDER_CODEC_VERSION: u16 = 1;

pub(crate) type DimKey = (u8, u16);

pub(crate) const fn dim_key(dim: TravelDimension) -> DimKey {
    match dim {
        TravelDimension::Overworld => (0, 0),
        TravelDimension::CinderRift => (1, 0),
        TravelDimension::Other(id) => (2, id),
    }
}

/// 炽隙快照编解码错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CinderCodecError {
    /// 魔数与 [`CINDER_CODEC_MAGIC`] 不符。
    BadMagic,
    /// 不支持的版本号。
    UnsupportedVersion(u16),
    /// CRC32 校验失败。
    ChecksumMismatch,
    /// 输入字节提前结束。
    Truncated,
    /// 正文后存在多余字节。
    TrailingBytes,
    /// 未知维度标签。
    InvalidDimensionTag(u8),
    /// 未知传送门轴向标签。
    InvalidPortalAxis(u8),
    /// 传送门外框尺寸越界。
    InvalidPortalSize(Coord, Coord),
    /// 坐标编码非法或外框坐标溢出。
    InvalidCoord,
    /// 重生锚充能超出上限。
    InvalidAnchorCharge(u8),
    /// 浮翼块累计游戏刻超出上限。
    InvalidFloatwingTicks(u64),
    /// 非法的布尔字节。
    InvalidBool(u8),
    /// 条目未按规范顺序排列。
    NonCanonicalOrder,
    /// 存在重复主键。
    DuplicateKey,
}

impl fmt::Display for CinderCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => f.write_str("bad cinder codec magic"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported cinder codec version {v}"),
            Self::ChecksumMismatch => f.write_str("cinder codec checksum mismatch"),
            Self::Truncated => f.write_str("cinder codec payload truncated"),
            Self::TrailingBytes => f.write_str("cinder codec trailing bytes"),
            Self::InvalidDimensionTag(t) => write!(f, "invalid dimension tag {t}"),
            Self::InvalidPortalAxis(a) => write!(f, "invalid portal axis tag {a}"),
            Self::InvalidPortalSize(w, h) => write!(f, "invalid portal size {w}x{h}"),
            Self::InvalidCoord => f.write_str("invalid 64-bit coord in cinder codec"),
            Self::InvalidAnchorCharge(c) => write!(f, "invalid anchor charge {c}"),
            Self::InvalidFloatwingTicks(t) => write!(f, "invalid floatwing hatch ticks {t}"),
            Self::InvalidBool(b) => write!(f, "invalid bool byte {b}"),
            Self::NonCanonicalOrder => f.write_str("cinder codec entries out of canonical order"),
            Self::DuplicateKey => f.write_str("duplicate key in cinder codec"),
        }
    }
}

impl std::error::Error for CinderCodecError {}

/// 单名玩家的炽隙重生锚、磁石绑定与以物易物游标持久化记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CinderPlayerRecord {
    /// 玩家唯一数字编号。
    pub player_id: u64,
    /// 绑定的炽隙重生锚位置及其当前充能状态。
    pub spawn_anchor: Option<(BlockPos, RespawnAnchorState)>,
    /// 随身指南针绑定的跨维磁石记录。
    pub lodestone: Option<LodestoneBinding>,
    /// 以物易物确定性随机种子。
    pub barter_seed: u64,
    /// 下一次以物易物抽取序号。
    pub barter_next_roll: u64,
    /// 是否已激怒附近以物易物部落。
    pub barter_provoked: bool,
}

/// 可确定性编解码的炽隙维度运行态快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CinderTravelSnapshot {
    portals: BTreeMap<(DimKey, BlockPos), PortalFrame>,
    anchors: BTreeMap<(DimKey, BlockPos), RespawnAnchorState>,
    floatwings: BTreeMap<(DimKey, BlockPos), FloatwingHatchState>,
    players: BTreeMap<u64, CinderPlayerRecord>,
}

impl CinderTravelSnapshot {
    /// 创建空快照。
    pub const fn new() -> Self {
        Self {
            portals: BTreeMap::new(),
            anchors: BTreeMap::new(),
            floatwings: BTreeMap::new(),
            players: BTreeMap::new(),
        }
    }

    /// 写入一座合法传送门外框，并返回其锚点端点。
    pub fn set_portal(
        &mut self,
        dim: TravelDimension,
        frame: PortalFrame,
    ) -> Result<PortalEndpoint, CinderCodecError> {
        if !is_valid_portal_size(frame.outer_width, frame.outer_height) {
            return Err(CinderCodecError::InvalidPortalSize(
                frame.outer_width,
                frame.outer_height,
            ));
        }
        let anchor = frame
            .checked_anchor()
            .ok_or(CinderCodecError::InvalidCoord)?;
        self.portals.insert((dim_key(dim), anchor), frame);
        Ok(PortalEndpoint { dim, anchor })
    }

    /// 按端点查询已记录的传送门外框。
    pub fn get_portal(&self, ep: PortalEndpoint) -> Option<PortalFrame> {
        self.portals.get(&(dim_key(ep.dim), ep.anchor)).copied()
    }

    /// 已记录传送门数量。
    pub fn portal_count(&self) -> usize {
        self.portals.len()
    }

    /// 记录指定维度坐标处的重生锚状态。
    pub fn set_anchor(&mut self, dim: TravelDimension, pos: BlockPos, state: RespawnAnchorState) {
        self.anchors.insert((dim_key(dim), pos), state);
    }

    /// 查询指定维度坐标处的重生锚状态。
    pub fn get_anchor(&self, dim: TravelDimension, pos: BlockPos) -> Option<RespawnAnchorState> {
        self.anchors.get(&(dim_key(dim), pos)).copied()
    }

    /// 已记录重生锚数量。
    pub fn anchor_count(&self) -> usize {
        self.anchors.len()
    }

    /// 记录指定维度坐标处的浮翼块补水孵化状态。
    pub fn set_floatwing(
        &mut self,
        dim: TravelDimension,
        pos: BlockPos,
        state: FloatwingHatchState,
    ) {
        self.floatwings.insert((dim_key(dim), pos), state);
    }

    /// 查询指定维度坐标处的浮翼块补水孵化状态。
    pub fn get_floatwing(
        &self,
        dim: TravelDimension,
        pos: BlockPos,
    ) -> Option<FloatwingHatchState> {
        self.floatwings.get(&(dim_key(dim), pos)).copied()
    }

    /// 已记录浮翼块数量。
    pub fn floatwing_count(&self) -> usize {
        self.floatwings.len()
    }

    /// 写入或覆盖一名玩家的持久化记录。
    pub fn set_player(&mut self, record: CinderPlayerRecord) {
        self.players.insert(record.player_id, record);
    }

    /// 查询指定玩家的持久化记录。
    pub fn get_player(&self, player_id: u64) -> Option<CinderPlayerRecord> {
        self.players.get(&player_id).copied()
    }

    /// 已记录玩家数量。
    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    /// 编码为带魔数、版本号与尾部 CRC32 的规范字节序列。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(64);
        out.extend_from_slice(&CINDER_CODEC_MAGIC);
        out.extend_from_slice(&CINDER_CODEC_VERSION.to_le_bytes());
        wire::encode_portals(&mut out, &self.portals);
        wire::encode_anchors(&mut out, &self.anchors);
        wire::encode_floatwings(&mut out, &self.floatwings);
        wire::encode_players(&mut out, &self.players);
        let crc = crc32(&out);
        out.extend_from_slice(&crc.to_le_bytes());
        out
    }

    /// 从规范字节序列解码快照并完成全部完整性校验。
    pub fn decode(bytes: &[u8]) -> Result<Self, CinderCodecError> {
        if bytes.len() < 10 {
            return Err(CinderCodecError::Truncated);
        }
        if bytes[..4] != CINDER_CODEC_MAGIC {
            return Err(CinderCodecError::BadMagic);
        }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != CINDER_CODEC_VERSION {
            return Err(CinderCodecError::UnsupportedVersion(version));
        }
        let (data, crc_bytes) = bytes.split_at(bytes.len() - 4);
        let expected = u32::from_le_bytes([crc_bytes[0], crc_bytes[1], crc_bytes[2], crc_bytes[3]]);
        if crc32(data) != expected {
            return Err(CinderCodecError::ChecksumMismatch);
        }
        let mut r = Reader(&data[6..]);
        let mut snap = Self::new();
        decode_portals(&mut r, &mut snap.portals)?;
        decode_anchors(&mut r, &mut snap.anchors)?;
        decode_floatwings(&mut r, &mut snap.floatwings)?;
        decode_players(&mut r, &mut snap.players)?;
        if !r.is_empty() {
            return Err(CinderCodecError::TrailingBytes);
        }
        Ok(snap)
    }
}
