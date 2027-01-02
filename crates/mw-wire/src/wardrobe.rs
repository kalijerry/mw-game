//! 同服玩家造型同步消息编解码与严格边界校验。
//!
//! 可选尾随扩展段（`0xA6`）随在场回执下发；未携带时输出零额外字节，旧固定样例逐字节不变。
//! 独立服务端仅转发稳定标识与单调序号，不读取模型、贴图或触发外部资源。
mod snapshot;

pub(crate) use snapshot::{read_optional, write};
pub use snapshot::{WardrobeEvent, WardrobeSnapshot};

use crate::{
    codec::{bytes, Input},
    WireError,
    WireError::{BadRun, TooLarge},
};

/// 造型同步协议版本。
pub const WARDROBE_VERSION: u8 = 1;
/// 在场回执中造型快照扩展段的前导标记（区别于 `0xA1`–`0xA5`）。
pub const WARDROBE_EXT_TAG: u8 = 0xA6;
/// 版本 1 上行选择负载的字节上限（不含外层帧头）。
pub const MAX_WARDROBE_REQ_BYTES: usize = 256;
/// 版本 1 服务端单人事件的字节上限（不含外层帧头）。
pub const MAX_WARDROBE_EVENT_BYTES: usize = 384;
/// 包名与造型标识的最大字节数。
pub const MAX_WARDROBE_ID_LEN: usize = 48;
/// 资源版本字符串的最大字节数。
pub const MAX_WARDROBE_VERSION_LEN: usize = 32;
/// 内置造型的保留包名。
pub const BUILTIN_PACK: &str = "builtin";
/// 内置造型的固定资源版本。
pub const BUILTIN_VERSION: &str = "1";

/// 校验包名或造型标识：1 至 48 字节，仅允许小写英文字母、数字、下划线和连字符。
pub fn valid_wardrobe_id(s: &str) -> bool {
    (1..=MAX_WARDROBE_ID_LEN).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

/// 校验资源版本：1 至 32 字节，首位为英文字母或数字，其余允许英文字母、数字、点、下划线和连字符。
pub fn valid_wardrobe_version(s: &str) -> bool {
    let mut bytes = s.bytes();
    (1..=MAX_WARDROBE_VERSION_LEN).contains(&s.len())
        && bytes.next().is_some_and(|b| b.is_ascii_alphanumeric())
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// 是否为内置保留造型键。
pub fn is_builtin_outfit_id(id: &str) -> bool {
    matches!(id, "smith" | "ranger" | "suit")
}

/// 一套可分享造型的稳定标识（不含路径、网址、显示名或资源内容）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutfitRef {
    /// 生效材质包标识；内置造型使用保留包名 `builtin`。
    pub pack: String,
    /// 衣橱条目或内置造型标识。
    pub id: String,
    /// 作者声明的资源版本，观察端逐字节核对。
    pub version: String,
}

impl OutfitRef {
    /// 校验包名、造型键、资源版本及保留名规则。
    pub fn validate(&self) -> Result<(), WireError> {
        if !valid_wardrobe_id(&self.pack)
            || !valid_wardrobe_id(&self.id)
            || !valid_wardrobe_version(&self.version)
        {
            return Err(BadRun);
        }
        if self.pack == BUILTIN_PACK {
            if !is_builtin_outfit_id(&self.id) || self.version != BUILTIN_VERSION {
                return Err(BadRun);
            }
        } else if is_builtin_outfit_id(&self.id) {
            return Err(BadRun);
        }
        Ok(())
    }

    pub(super) fn write(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        self.validate()?;
        bytes(out, self.pack.as_bytes());
        bytes(out, self.id.as_bytes());
        bytes(out, self.version.as_bytes());
        Ok(())
    }

    pub(super) fn read(input: &mut Input<'_>) -> Result<Self, WireError> {
        let pack = std::str::from_utf8(input.bytes()?).map_err(|_| BadRun)?;
        let id = std::str::from_utf8(input.bytes()?).map_err(|_| BadRun)?;
        let version = std::str::from_utf8(input.bytes()?).map_err(|_| BadRun)?;
        let out = Self {
            pack: pack.to_owned(),
            id: id.to_owned(),
            version: version.to_owned(),
        };
        out.validate()?;
        Ok(out)
    }
}

/// 客户端提交的本人造型选择（不含玩家编号、加入代号或序号）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WardrobeChoice {
    /// 消息协议版本，固定为 [`WARDROBE_VERSION`]。
    pub version: u8,
    /// 当前要分享的造型；`None` 表示撤销分享。
    pub look: Option<OutfitRef>,
}

impl WardrobeChoice {
    /// 构造版本 1 的分享或撤销选择。
    pub fn new(look: Option<OutfitRef>) -> Self {
        Self {
            version: WARDROBE_VERSION,
            look,
        }
    }

    /// 编码为紧凑上行负载，超过 [`MAX_WARDROBE_REQ_BYTES`] 时拒收。
    pub fn encode(&self) -> Result<Vec<u8>, WireError> {
        if self.version != WARDROBE_VERSION {
            return Err(BadRun);
        }
        let mut out = Vec::with_capacity(64);
        out.push(self.version);
        match &self.look {
            None => out.push(0),
            Some(look) => {
                out.push(1);
                look.write(&mut out)?;
            }
        }
        if out.len() > MAX_WARDROBE_REQ_BYTES {
            return Err(TooLarge(out.len()));
        }
        Ok(out)
    }

    /// 先校验长度上限再解码，拒绝未知版本、非法标识与尾随字节。
    pub fn decode(raw: &[u8]) -> Result<Self, WireError> {
        if raw.is_empty() {
            return Err(WireError::Truncated);
        }
        if raw.len() > MAX_WARDROBE_REQ_BYTES {
            return Err(TooLarge(raw.len()));
        }
        let mut input = Input::new(raw)?;
        let version = input.byte()?;
        if version != WARDROBE_VERSION {
            return Err(BadRun);
        }
        let look = match input.byte()? {
            0 => None,
            1 => Some(OutfitRef::read(&mut input)?),
            _ => return Err(BadRun),
        };
        input.end()?;
        Ok(Self { version, look })
    }
}
