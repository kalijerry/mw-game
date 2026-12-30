//! 矿脉发现记录的紧凑二进制编解码与校验，并向同包编解码模块提供共享头/文本/类型辅助函数。
//! 全部世界坐标保持 64 位 [`mw_coord::Coord`]。

use crate::{SiteKey, SiteKind, SiteOverlayNode, VeinStatus};
use mw_save::{Reader, Writer};
use std::collections::BTreeSet;

const DISCOVERY_MAGIC: [u8; 4] = *b"MVDR";
pub(crate) const CODEC_VERSION: u8 = 1;

/// 矿种或流体名称允许的最大字节长度。
pub const MAX_SPECIES_NAME_LEN: usize = 64;
/// 单条发现记录允许的最大副矿种数量。
pub const MAX_SECONDARY_COUNT: usize = 16;
/// 发现记录允许的最大矿脉水平覆盖半径（方块）。
pub const MAX_VEIN_RADIUS: u32 = 4096;

pub(crate) fn write_header(w: &mut Writer, magic: [u8; 4]) {
    for b in magic {
        w.u8(b);
    }
    w.u8(CODEC_VERSION);
}

pub(crate) fn read_header(r: &mut Reader<'_>, expected_magic: [u8; 4]) -> Result<(), String> {
    let mut got = [0u8; 4];
    for slot in &mut got {
        *slot = r.u8()?;
    }
    if got != expected_magic {
        return Err("编解码头标识不匹配".into());
    }
    if r.u8()? != CODEC_VERSION {
        return Err("编解码版本不支持".into());
    }
    Ok(())
}

pub(crate) fn kind_to_u8(kind: SiteKind) -> u8 {
    match kind {
        SiteKind::Deposit => 0,
        SiteKind::FluidField => 1,
        SiteKind::Ruin => 2,
    }
}

pub(crate) fn kind_from_u8(v: u8) -> Result<SiteKind, String> {
    match v {
        0 => Ok(SiteKind::Deposit),
        1 => Ok(SiteKind::FluidField),
        2 => Ok(SiteKind::Ruin),
        _ => Err("未知场地类型".into()),
    }
}

pub(crate) fn validate_text(
    text: &str,
    max_len: usize,
    allow_empty: bool,
    label: &str,
) -> Result<(), String> {
    if !allow_empty && text.trim().is_empty() {
        return Err(format!("{label}不能为空"));
    }
    if text.len() > max_len {
        return Err(format!("{label}长度超过上限 {max_len}"));
    }
    if text.chars().any(char::is_control) {
        return Err(format!("{label}包含非法控制字符"));
    }
    Ok(())
}

/// 勘探扫描产生的单条矿脉/流体脉/遗迹发现记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VeinDiscoveryRecord {
    /// 被发现的场地键（含类型与 64 位坐标）。
    pub site: SiteKey,
    /// 主矿种、流体名或遗迹标识。
    pub primary: String,
    /// 副矿种或伴生流体列表（不得与主矿种重复或自重复）。
    pub secondary: Vec<String>,
    /// 水平覆盖半径（方块单位，上限 [`MAX_VEIN_RADIUS`]）。
    pub radius: u32,
    /// 发现时的开采状态。
    pub status: VeinStatus,
    /// 可选实测剩余储量（流体田为千分比 `0..=1000`）。
    pub remaining: Option<u32>,
    /// 发现时刻的游戏毫秒时间戳。
    pub discovered_ms: u64,
    /// 发现该场地的玩家编号。
    pub source_player: u64,
}

impl VeinDiscoveryRecord {
    /// 校验发现记录字段范围、名称长度与副矿种规范性。
    pub fn validate(&self) -> Result<(), String> {
        validate_text(&self.primary, MAX_SPECIES_NAME_LEN, false, "主矿种")?;
        if self.secondary.len() > MAX_SECONDARY_COUNT {
            return Err("副矿种数量超过上限".into());
        }
        let mut seen = BTreeSet::new();
        for s in &self.secondary {
            validate_text(s, MAX_SPECIES_NAME_LEN, false, "副矿种")?;
            if s == &self.primary {
                return Err("副矿种不得与主矿种重复".into());
            }
            if !seen.insert(s.as_str()) {
                return Err("副矿种存在重复项".into());
            }
        }
        if self.radius > MAX_VEIN_RADIUS {
            return Err("矿脉覆盖半径超过上限".into());
        }
        if self.site.kind == SiteKind::FluidField {
            if let Some(rem) = self.remaining {
                if rem > 1000 {
                    return Err("流体储量超出千分比范围".into());
                }
            }
        }
        Ok(())
    }

    /// 转换为地图叠加层节点。
    pub fn into_overlay_node(self) -> SiteOverlayNode {
        SiteOverlayNode::new(
            self.site.kind,
            self.site.pos,
            self.primary,
            self.secondary,
            self.radius,
            self.status,
            self.remaining,
            self.discovered_ms,
        )
    }

    /// 编码为紧凑小端字节串；编码前执行完整校验。
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut w = Writer::new();
        write_header(&mut w, DISCOVERY_MAGIC);
        w.u8(kind_to_u8(self.site.kind))
            .coords(self.site.pos)
            .str(&self.primary)
            .u8(self.secondary.len() as u8);
        for s in &self.secondary {
            w.str(s);
        }
        w.u32(self.radius)
            .u8(self.status.as_u8())
            .u8(u8::from(self.remaining.is_some()));
        if let Some(rem) = self.remaining {
            w.u32(rem);
        }
        w.u64(self.discovered_ms).u64(self.source_player);
        Ok(w.finish())
    }

    /// 解码并严格校验发现记录；拒绝版本不符、越界、非法字段与尾部多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        read_header(&mut r, DISCOVERY_MAGIC)?;
        let kind = kind_from_u8(r.u8()?)?;
        let pos = r.coords()?;
        let primary = r.str()?.to_owned();
        let sec_len = r.u8()? as usize;
        if sec_len > MAX_SECONDARY_COUNT {
            return Err("副矿种数量超过上限".into());
        }
        let mut secondary = Vec::with_capacity(sec_len);
        for _ in 0..sec_len {
            secondary.push(r.str()?.to_owned());
        }
        let radius = r.u32()?;
        let status = VeinStatus::from_u8(r.u8()?).ok_or("未知矿脉状态")?;
        let remaining = match r.u8()? {
            0 => None,
            1 => Some(r.u32()?),
            _ => return Err("剩余储量标志无效".into()),
        };
        let discovered_ms = r.u64()?;
        let source_player = r.u64()?;
        if !r.is_empty() {
            return Err("发现记录存在多余字节".into());
        }
        let record = Self {
            site: SiteKey { kind, pos },
            primary,
            secondary,
            radius,
            status,
            remaining,
            discovered_ms,
            source_player,
        };
        record.validate()?;
        Ok(record)
    }
}
