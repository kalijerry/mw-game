//! 16 角度地面/4 向贴墙旗帜放置校验、盾牌纹章载荷与地图永久旗帜地标编解码。

use crate::building_palette::DyeColor;
use crate::loom_banner::{BannerDesign, BannerError};
use mw_world::Coord;

/// 地面插放旗帜的离散朝向步进总数（每步 22.5°）。
pub const BANNER_GROUND_STEPS: u8 = 16;
/// 盾牌纹章载荷魔数（区分裸旗帜字节流）。
pub const SHIELD_CODEC_MAGIC: [u8; 2] = *b"SH";
/// 盾牌纹章载荷版本号。
pub const SHIELD_CODEC_VERSION: u8 = 1;
/// 承载纹章的木盾物品键。
pub const ITEM_WOOD_SHIELD: &str = "shield_wood";
/// 地图旗帜地标编码版本号。
pub const LANDMARK_CODEC_VERSION: u8 = 1;
/// 单张已绘制地图允许记录的永久旗帜地标上限。
pub const MAX_MAP_LANDMARKS: usize = 64;
/// 单条地标名称 UTF-8 字节上限。
pub const MAX_LANDMARK_NAME_BYTES: usize = 64;

/// 贴墙旗帜的 4 个水平朝向（旗面朝外，支撑格在反方向一格）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BannerWallFacing {
    /// 朝北（-Z）。
    North,
    /// 朝东（+X）。
    East,
    /// 朝南（+Z）。
    South,
    /// 朝西（-X）。
    West,
}

/// 旗帜放置姿态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BannerPlacement {
    /// 地面插放，朝向量化步进 `0..16`（对应 `step * 22.5°`）。
    Ground(u8),
    /// 贴墙悬挂，旗面朝外方向。
    Wall(BannerWallFacing),
}

/// 旗帜放置校验错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacementError {
    /// 不支持倒挂于底面（天花板）。
    CeilingNotSupported,
    /// 非法受击法向。
    InvalidNormal,
    /// 地面朝向步进超出 `0..16`。
    InvalidAngleStep(u8),
    /// 支撑格不存在实体方块。
    MissingSupport,
    /// 支撑格坐标计算发生 64 位溢出。
    CoordinateOverflow,
}

/// 将任意偏航角（度）确定性量化到 `0..16`；非有限值回退为 `0`。
pub fn quantize_ground_angle(yaw_deg: f64) -> u8 {
    let steps = BANNER_GROUND_STEPS as i64;
    match yaw_deg.is_finite() {
        true => ((yaw_deg.rem_euclid(360.0) / 22.5).round() as i64).rem_euclid(steps) as u8,
        false => 0,
    }
}

impl BannerPlacement {
    /// 由受击面法向与偏航角（度）推导放置姿态。
    pub fn from_hit(normal: [Coord; 3], yaw_deg: f64) -> Result<Self, PlacementError> {
        match normal {
            [0, 1, 0] => Ok(Self::Ground(quantize_ground_angle(yaw_deg))),
            [0, -1, 0] => Err(PlacementError::CeilingNotSupported),
            [0, 0, -1] => Ok(Self::Wall(BannerWallFacing::North)),
            [1, 0, 0] => Ok(Self::Wall(BannerWallFacing::East)),
            [0, 0, 1] => Ok(Self::Wall(BannerWallFacing::South)),
            [-1, 0, 0] => Ok(Self::Wall(BannerWallFacing::West)),
            _ => Err(PlacementError::InvalidNormal),
        }
    }
    /// 返回支撑该旗帜所需的方块坐标（溢出返回 `None`）。
    pub fn support_pos(self, [x, y, z]: [Coord; 3]) -> Option<[Coord; 3]> {
        let [dx, dy, dz] = match self {
            Self::Ground(_) => [0, -1, 0],
            Self::Wall(BannerWallFacing::North) => [0, 0, 1],
            Self::Wall(BannerWallFacing::East) => [-1, 0, 0],
            Self::Wall(BannerWallFacing::South) => [0, 0, -1],
            Self::Wall(BannerWallFacing::West) => [1, 0, 0],
        };
        Some([x.checked_add(dx)?, y.checked_add(dy)?, z.checked_add(dz)?])
    }
    /// 校验姿态与支撑格实体条件，通过时返回支撑格坐标。
    pub fn validate(
        self,
        pos: [Coord; 3],
        solid: impl FnOnce([Coord; 3]) -> bool,
    ) -> Result<[Coord; 3], PlacementError> {
        if let Self::Ground(s @ BANNER_GROUND_STEPS..) = self {
            return Err(PlacementError::InvalidAngleStep(s));
        }
        let sup = self
            .support_pos(pos)
            .ok_or(PlacementError::CoordinateOverflow)?;
        solid(sup)
            .then_some(sup)
            .ok_or(PlacementError::MissingSupport)
    }
}

/// 印在木盾正面的纹章载荷（复用 [`BannerDesign`] 规则与编解码）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShieldCrest {
    /// 盾面引用的旗帜纹章设计。
    pub design: BannerDesign,
}

/// 盾牌纹章合成与编解码错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShieldCrestError {
    /// 盾牌已有纹章，拒绝覆盖。
    AlreadyDecorated,
    /// 魔数头或版本号非法。
    InvalidHeader(u8),
    /// 内嵌旗帜纹章编解码错误。
    Banner(BannerError),
}

impl ShieldCrest {
    /// 将旗帜纹章合成到素面木盾；已有纹章时拒绝覆盖。
    pub fn apply(existing: Option<&Self>, d: &BannerDesign) -> Result<Self, ShieldCrestError> {
        existing
            .is_none()
            .then(|| Self { design: d.clone() })
            .ok_or(ShieldCrestError::AlreadyDecorated)
    }
    /// 紧凑序列化：`[b'S', b'H', version, ...BannerDesign::encode()]`。
    pub fn encode(&self) -> Vec<u8> {
        [
            &SHIELD_CODEC_MAGIC[..],
            &[SHIELD_CODEC_VERSION],
            &self.design.encode(),
        ]
        .concat()
    }
    /// 严格反序列化，拒绝非盾牌头、未知版本及非法内嵌字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, ShieldCrestError> {
        let [m0, m1, ver, rest @ ..] = bytes else {
            return Err(ShieldCrestError::Banner(BannerError::Truncated));
        };
        if [*m0, *m1] != SHIELD_CODEC_MAGIC || *ver != SHIELD_CODEC_VERSION {
            return Err(ShieldCrestError::InvalidHeader(*ver));
        }
        BannerDesign::decode(rest)
            .map(|design| Self { design })
            .map_err(ShieldCrestError::Banner)
    }
}

/// 已绘制地图上的永久旗帜地标。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapLandmark {
    /// 旗帜所在世界格 64 位坐标。
    pub pos: [Coord; 3],
    /// 地标颜色（与旗帜底色一致）。
    pub color: DyeColor,
    /// 地标名称（去首尾空白后的非空 UTF-8）。
    pub name: String,
}

/// 添加或更新旗帜地标的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LandmarkChange {
    /// 新增地标。
    Added,
    /// 同坐标原地更新。
    Updated,
    /// 同坐标完全一致，无变更。
    Unchanged,
}

/// 地图旗帜地标校验与编解码错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapLandmarkError {
    /// 名称为空或超过字节上限。
    InvalidName,
    /// 地标数量已达上限。
    LimitReached,
    /// 编码数据中存在重复坐标。
    DuplicatePosition,
    /// 未知编码版本号或非法颜色编号。
    InvalidCode(u8),
    /// 字节流截断、尾随或非合法 UTF-8。
    CorruptStream,
}

fn clean_name(raw: &str) -> Result<String, MapLandmarkError> {
    let s = raw.trim();
    (!s.is_empty() && s.len() <= MAX_LANDMARK_NAME_BYTES)
        .then(|| s.to_owned())
        .ok_or(MapLandmarkError::InvalidName)
}

/// 单张已绘制地图的永久旗帜地标集合（按 64 位 [`Coord`] 去重）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapLandmarks {
    entries: Vec<MapLandmark>,
}

impl MapLandmarks {
    /// 返回全部地标。
    pub fn entries(&self) -> &[MapLandmark] {
        &self.entries
    }
    /// 按坐标查找地标。
    pub fn get_at(&self, pos: [Coord; 3]) -> Option<&MapLandmark> {
        self.entries.iter().find(|e| e.pos == pos)
    }
    /// 添加或原地更新指定坐标地标，同坐标不重复。
    pub fn upsert(
        &mut self,
        pos: [Coord; 3],
        color: DyeColor,
        raw: &str,
    ) -> Result<LandmarkChange, MapLandmarkError> {
        let name = clean_name(raw)?;
        if let Some(e) = self.entries.iter_mut().find(|e| e.pos == pos) {
            if e.color == color && e.name == name {
                return Ok(LandmarkChange::Unchanged);
            }
            (e.color, e.name) = (color, name);
            return Ok(LandmarkChange::Updated);
        }
        if self.entries.len() >= MAX_MAP_LANDMARKS {
            return Err(MapLandmarkError::LimitReached);
        }
        self.entries.push(MapLandmark { pos, color, name });
        Ok(LandmarkChange::Added)
    }
    /// 删除指定坐标地标并返回被移除项。
    pub fn remove_at(&mut self, pos: [Coord; 3]) -> Option<MapLandmark> {
        Some(
            self.entries
                .remove(self.entries.iter().position(|e| e.pos == pos)?),
        )
    }
    /// 紧凑二进制序列化（小端序 64 位坐标）。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![LANDMARK_CODEC_VERSION, self.entries.len() as u8];
        for e in &self.entries {
            for a in e.pos {
                out.extend_from_slice(&a.to_le_bytes());
            }
            let cid = DyeColor::ALL.iter().position(|&c| c == e.color).unwrap();
            out.extend_from_slice(&[cid as u8, e.name.len() as u8]);
            out.extend_from_slice(e.name.as_bytes());
        }
        out
    }
    /// 严格反序列化，拒绝截断、尾随、重复坐标、非法版本/颜色与超长名称。
    pub fn decode(bytes: &[u8]) -> Result<Self, MapLandmarkError> {
        use MapLandmarkError as E;
        let ([ver, count_b], mut rest) = bytes.split_first_chunk::<2>().ok_or(E::CorruptStream)?;
        (*ver == LANDMARK_CODEC_VERSION)
            .then_some(())
            .ok_or(E::InvalidCode(*ver))?;
        let count = *count_b as usize;
        (count <= MAX_MAP_LANDMARKS)
            .then_some(())
            .ok_or(E::LimitReached)?;
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            let (h, tail) = rest.split_at_checked(26).ok_or(E::CorruptStream)?;
            let r = |o| Coord::from_le_bytes(h[o..o + 8].try_into().unwrap());
            let pos = [r(0), r(8), r(16)];
            let c = DyeColor::ALL
                .get(h[24] as usize)
                .copied()
                .ok_or(E::InvalidCode(h[24]))?;
            let (nb, next) = tail
                .split_at_checked(h[25] as usize)
                .ok_or(E::CorruptStream)?;
            let name = clean_name(std::str::from_utf8(nb).map_err(|_| E::CorruptStream)?)?;
            if entries.iter().any(|e: &MapLandmark| e.pos == pos) {
                return Err(E::DuplicatePosition);
            }
            entries.push(MapLandmark {
                pos,
                color: c,
                name,
            });
            rest = next;
        }
        rest.is_empty()
            .then_some(Self { entries })
            .ok_or(E::CorruptStream)
    }
}
