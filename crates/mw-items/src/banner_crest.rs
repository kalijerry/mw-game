//! 旗帜与盾牌多层纹章载荷的确定性二进制编解码与校验规则。
//!
//! 复用 [`StandardDye`] 16 色调色板与 `mw_payload::Payload` 容器；
//! 编码采用固定字节布局 `[tag, version, base_id, layer_count, (pattern_id, color_id)..., has_label, (len, utf8)...]`，
//! 不依赖时钟、线程或随机源，单机与独立服务端共用。

use mw_payload::{Payload, MAX_BYTES};
use serde::{Deserialize, Serialize};

use crate::armor_dye::StandardDye;
pub use crate::banner_crest_codec::CrestError;
use crate::banner_crest_codec::{
    clean_label, decode_with_tag, encode_with_tag, TAG_BANNER, TAG_SHIELD,
};
pub use crate::banner_crest_patterns::{CrestPattern, CrestPatternTier};

/// 旗帜纹章在物品堆附加数据中的载荷域名（`payload.banner_crest`）。
pub const BANNER_CREST_DOMAIN: &str = "banner_crest";
/// 盾牌纹章在物品堆附加数据中的载荷域名（`payload.shield_crest`）。
pub const SHIELD_CREST_DOMAIN: &str = "shield_crest";
/// 旗帜/盾牌纹章二进制编码版本号。
pub const BANNER_CREST_VERSION: u8 = 1;
/// 单面旗帜或盾牌允许叠加的最大图案层数。
pub const MAX_CREST_LAYERS: usize = 6;
/// 可选旗帜地标名称的 UTF-8 字节上限。
pub const MAX_CREST_LABEL_BYTES: usize = 64;

/// 单层纹章图案。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CrestLayer {
    /// 花纹模板。
    pub pattern: CrestPattern,
    /// 图层染料颜色。
    pub color: StandardDye,
}

/// 旗帜完整纹章载荷（底色 + 至多 6 层叠加图案 + 可选地标名称）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BannerCrest {
    base: StandardDye,
    layers: Vec<CrestLayer>,
    label: Option<String>,
}

impl BannerCrest {
    /// 创建纯底色且无名称的旗帜纹章。
    pub fn new(base: StandardDye) -> Self {
        Self {
            base,
            layers: Vec::new(),
            label: None,
        }
    }

    /// 由底色、图案层与可选名称构造并执行完整规则校验。
    pub fn from_parts(
        base: StandardDye,
        layers: Vec<CrestLayer>,
        label: Option<&str>,
    ) -> Result<Self, CrestError> {
        if layers.len() > MAX_CREST_LAYERS {
            return Err(CrestError::LayerLimitExceeded(layers.len()));
        }
        Ok(Self {
            base,
            layers,
            label: clean_label(label)?,
        })
    }

    /// 返回旗帜底色。
    pub fn base(&self) -> StandardDye {
        self.base
    }

    /// 返回按叠加顺序排列的图案层。
    pub fn layers(&self) -> &[CrestLayer] {
        &self.layers
    }

    /// 返回已去首尾空白的可选地标名称。
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// 设置或清除可选地标名称。
    pub fn set_label(&mut self, raw: Option<&str>) -> Result<(), CrestError> {
        self.label = clean_label(raw)?;
        Ok(())
    }

    /// 在最顶层追加一层图案，超过 6 层上限时拒绝。
    pub fn add_layer(
        &mut self,
        pattern: CrestPattern,
        color: StandardDye,
    ) -> Result<(), CrestError> {
        if self.layers.len() >= MAX_CREST_LAYERS {
            return Err(CrestError::LayerLimitExceeded(self.layers.len() + 1));
        }
        self.layers.push(CrestLayer { pattern, color });
        Ok(())
    }

    /// 移除并返回最顶层图案。
    pub fn pop_layer(&mut self) -> Option<CrestLayer> {
        self.layers.pop()
    }

    /// 按固定二进制格式编码为旗帜字节流。
    pub fn encode(&self) -> Vec<u8> {
        encode_with_tag(TAG_BANNER, self)
    }

    /// 严格解码旗帜字节流，拒绝非法标记、版本、超层、截断与尾随字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, CrestError> {
        decode_with_tag(TAG_BANNER, bytes)
    }

    /// 打包为 `mw_payload::Payload`（域名为 [`BANNER_CREST_DOMAIN`]）。
    pub fn to_payload(&self) -> Result<Payload, CrestError> {
        let bytes = self.encode();
        if bytes.len() > MAX_BYTES {
            return Err(CrestError::TooLarge(bytes.len()));
        }
        Ok(Payload {
            domain: BANNER_CREST_DOMAIN.to_owned(),
            version: BANNER_CREST_VERSION,
            bytes,
        })
    }

    /// 从 `mw_payload::Payload` 严格还原旗帜纹章。
    pub fn from_payload(payload: &Payload) -> Result<Self, CrestError> {
        if payload.domain != BANNER_CREST_DOMAIN {
            return Err(CrestError::InvalidDomain);
        }
        if payload.version != BANNER_CREST_VERSION {
            return Err(CrestError::InvalidVersion(payload.version));
        }
        Self::decode(&payload.bytes)
    }
}

/// 印在木盾正面的纹章载荷（复用 [`BannerCrest`] 规则，使用独立标记字节与域名）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShieldCrestPayload {
    banner: BannerCrest,
}

impl ShieldCrestPayload {
    /// 将旗帜纹章印到素面木盾；若盾牌已有纹章则拒绝覆盖。
    pub fn apply(existing: Option<&Self>, banner: &BannerCrest) -> Result<Self, CrestError> {
        if existing.is_some() {
            return Err(CrestError::AlreadyDecorated);
        }
        Ok(Self {
            banner: banner.clone(),
        })
    }

    /// 返回盾面承载的旗帜纹章设计。
    pub fn banner(&self) -> &BannerCrest {
        &self.banner
    }

    /// 按固定二进制格式编码为盾牌纹章字节流。
    pub fn encode(&self) -> Vec<u8> {
        encode_with_tag(TAG_SHIELD, &self.banner)
    }

    /// 严格解码盾牌纹章字节流。
    pub fn decode(bytes: &[u8]) -> Result<Self, CrestError> {
        decode_with_tag(TAG_SHIELD, bytes).map(|banner| Self { banner })
    }

    /// 打包为 `mw_payload::Payload`（域名为 [`SHIELD_CREST_DOMAIN`]）。
    pub fn to_payload(&self) -> Result<Payload, CrestError> {
        let bytes = self.encode();
        if bytes.len() > MAX_BYTES {
            return Err(CrestError::TooLarge(bytes.len()));
        }
        Ok(Payload {
            domain: SHIELD_CREST_DOMAIN.to_owned(),
            version: BANNER_CREST_VERSION,
            bytes,
        })
    }

    /// 从 `mw_payload::Payload` 严格还原盾牌纹章。
    pub fn from_payload(payload: &Payload) -> Result<Self, CrestError> {
        if payload.domain != SHIELD_CREST_DOMAIN {
            return Err(CrestError::InvalidDomain);
        }
        if payload.version != BANNER_CREST_VERSION {
            return Err(CrestError::InvalidVersion(payload.version));
        }
        Self::decode(&payload.bytes)
    }
}
