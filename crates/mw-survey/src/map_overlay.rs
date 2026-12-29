//! 矿脉与地下流体脉叠加层节点模型：使用 64 位 [`Coord`] 坐标，记录主副矿种、
//! 水平覆盖半径、开采状态与稳定图标标识；支持规范化、CRDT 合并与紧凑编解码。

use crate::{SiteKey, SiteKind};
use mw_coord::Coord;
use mw_save::{Reader, Writer};
use std::collections::BTreeSet;

/// 矿脉或流体脉的开采状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VeinStatus {
    /// 待开采。
    Pending = 0,
    /// 已开采（正在开发或已有开采记录）。
    Active = 1,
    /// 已枯竭。
    Depleted = 2,
}

impl VeinStatus {
    /// 转为稳定编码字节。
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// 从字节解码状态。
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Pending),
            1 => Some(Self::Active),
            2 => Some(Self::Depleted),
            _ => None,
        }
    }
}

/// 依据场地类型与主矿种/流体名生成稳定图标标识。
pub fn icon_for_site(kind: SiteKind, primary: &str) -> String {
    let prefix = match kind {
        SiteKind::Deposit => "ore",
        SiteKind::FluidField => "fluid",
        SiteKind::Ruin => "ruin",
    };
    let name = primary.trim().to_ascii_lowercase();
    if name.is_empty() {
        format!("{prefix}:unknown")
    } else {
        format!("{prefix}:{name}")
    }
}

/// 叠加层中的单个矿脉/流体脉/遗迹节点。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteOverlayNode {
    /// 场地类型。
    pub kind: SiteKind,
    /// 世界方块坐标 `[x, y, z]`（64 位 `Coord`）。
    pub pos: [Coord; 3],
    /// 主矿种、流体名或遗迹标识。
    pub primary: String,
    /// 副矿种或伴生流体列表（规范化时去重升序）。
    pub secondary: Vec<String>,
    /// 水平覆盖半径（方块单位）。
    pub radius: u32,
    /// 当前开采状态。
    pub status: VeinStatus,
    /// 可选实测剩余储量（流体田为千分比 `0..=1000`）。
    pub remaining: Option<u32>,
    /// 最后更新的游戏毫秒时间戳。
    pub updated_ms: u64,
}

impl SiteOverlayNode {
    /// 构造新的叠加节点。
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: SiteKind,
        pos: [Coord; 3],
        primary: impl Into<String>,
        secondary: Vec<String>,
        radius: u32,
        status: VeinStatus,
        remaining: Option<u32>,
        updated_ms: u64,
    ) -> Self {
        let node = Self {
            kind,
            pos,
            primary: primary.into(),
            secondary,
            radius,
            status,
            remaining,
            updated_ms,
        };
        node.normalized()
    }

    /// 返回对应的 [`SiteKey`]。
    pub const fn key(&self) -> SiteKey {
        SiteKey {
            kind: self.kind,
            pos: self.pos,
        }
    }

    /// 返回该节点对应的矿种图标标识。
    pub fn icon_id(&self) -> String {
        icon_for_site(self.kind, &self.primary)
    }

    /// 规范化副矿种（去重、排序、剔除空串与主矿种重复项）及流体储量范围。
    pub fn normalized(mut self) -> Self {
        let set: BTreeSet<String> = self
            .secondary
            .into_iter()
            .filter(|s| !s.is_empty() && s != &self.primary)
            .collect();
        self.secondary = set.into_iter().collect();
        if self.kind == SiteKind::FluidField {
            if let Some(r) = &mut self.remaining {
                *r = (*r).min(1000);
            }
        }
        self
    }

    /// 主矿种或任意副矿种是否与给定名称精确匹配。
    pub fn has_species(&self, name: &str) -> bool {
        self.primary == name || self.secondary.iter().any(|s| s == name)
    }

    /// 合并两个同键节点（满足交换律、结合律与幂等性）。
    pub fn merged(&self, other: &Self) -> Self {
        let (a, b) = (self.clone().normalized(), other.clone().normalized());
        let (newer, older) = if a.updated_ms > b.updated_ms {
            (a, b)
        } else if b.updated_ms > a.updated_ms {
            (b, a)
        } else if a.status > b.status {
            (a, b)
        } else if b.status > a.status {
            (b, a)
        } else if a.remaining <= b.remaining {
            (a, b)
        } else {
            (b, a)
        };
        let primary = if !newer.primary.is_empty() {
            newer.primary.clone()
        } else {
            older.primary.clone()
        };
        let mut sec: BTreeSet<String> = newer
            .secondary
            .into_iter()
            .chain(older.secondary)
            .filter(|s| !s.is_empty() && s != &primary)
            .collect();
        if !older.primary.is_empty() && older.primary != primary {
            sec.insert(older.primary);
        }
        let remaining = match (newer.remaining, older.remaining) {
            (Some(r), _) if newer.updated_ms > older.updated_ms => Some(r),
            (Some(x), Some(y)) => Some(x.min(y)),
            (r, None) | (None, r) => r,
        };
        Self {
            kind: newer.kind,
            pos: newer.pos,
            primary,
            secondary: sec.into_iter().collect(),
            radius: newer.radius.max(older.radius),
            status: newer.status,
            remaining,
            updated_ms: newer.updated_ms.max(older.updated_ms),
        }
    }

    pub(crate) fn write_to(&self, w: &mut Writer) {
        w.u8(self.kind as u8)
            .coords(self.pos)
            .str(&self.primary)
            .u32(self.secondary.len() as u32);
        for s in &self.secondary {
            w.str(s);
        }
        w.u32(self.radius)
            .u8(self.status.as_u8())
            .u8(u8::from(self.remaining.is_some()));
        if let Some(r) = self.remaining {
            w.u32(r);
        }
        w.u64(self.updated_ms);
    }

    pub(crate) fn read_from(r: &mut Reader<'_>) -> Result<Self, String> {
        let kind = match r.u8()? {
            0 => SiteKind::Deposit,
            1 => SiteKind::FluidField,
            2 => SiteKind::Ruin,
            _ => return Err("未知叠加节点类型".into()),
        };
        let pos = r.coords()?;
        let primary = r.str()?.to_owned();
        let sec_len = r.u32()? as usize;
        let mut secondary = Vec::with_capacity(sec_len.min(64));
        for _ in 0..sec_len {
            secondary.push(r.str()?.to_owned());
        }
        let radius = r.u32()?;
        let status = VeinStatus::from_u8(r.u8()?).ok_or("未知矿脉状态")?;
        let remaining = match r.u8()? {
            0 => None,
            1 => {
                let v = r.u32()?;
                if kind == SiteKind::FluidField && v > 1000 {
                    return Err("流体储量超出千分比范围".into());
                }
                Some(v)
            }
            _ => return Err("剩余储量标志无效".into()),
        };
        let updated_ms = r.u64()?;
        Ok(Self::new(
            kind, pos, primary, secondary, radius, status, remaining, updated_ms,
        ))
    }
}
