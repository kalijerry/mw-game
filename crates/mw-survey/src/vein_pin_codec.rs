//! 一键标点与取消标点指令的紧凑二进制编解码、校验及应用到 [`VeinWaypointBook`]。

use crate::vein_map_codec::{kind_from_u8, kind_to_u8, read_header, validate_text, write_header};
use crate::{OverlayLayer, SiteKey, VeinWaypointBook};
use mw_save::{Reader, Writer};

const PIN_MAGIC: [u8; 4] = *b"MVPN";

/// 路标自定义标签允许的最大字节长度。
pub const MAX_PIN_LABEL_LEN: usize = 64;

/// 一键标点或取消标点指令（供本地持久化回放与联机同步复用）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VeinPinAction {
    /// 为目标矿脉场地添加或更新路标。
    Pin {
        /// 目标场地键。
        site: SiteKey,
        /// 可选自定义短标签；为 `None` 时使用节点默认标签。
        label: Option<String>,
        /// 操作发生的游戏毫秒时间戳。
        at_ms: u64,
    },
    /// 取消指定矿脉场地的路标。
    Unpin {
        /// 目标场地键。
        site: SiteKey,
        /// 操作发生的游戏毫秒时间戳。
        at_ms: u64,
    },
}

impl VeinPinAction {
    /// 校验标点指令标签合法性。
    pub fn validate(&self) -> Result<(), String> {
        if let Self::Pin {
            label: Some(text), ..
        } = self
        {
            validate_text(text, MAX_PIN_LABEL_LEN, false, "路标标签")?;
        }
        Ok(())
    }

    /// 编码为紧凑小端字节串。
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut w = Writer::new();
        write_header(&mut w, PIN_MAGIC);
        match self {
            Self::Pin { site, label, at_ms } => {
                w.u8(1)
                    .u8(kind_to_u8(site.kind))
                    .coords(site.pos)
                    .u8(u8::from(label.is_some()));
                if let Some(text) = label {
                    w.str(text);
                }
                w.u64(*at_ms);
            }
            Self::Unpin { site, at_ms } => {
                w.u8(0)
                    .u8(kind_to_u8(site.kind))
                    .coords(site.pos)
                    .u64(*at_ms);
            }
        }
        Ok(w.finish())
    }

    /// 解码并严格校验标点指令。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        read_header(&mut r, PIN_MAGIC)?;
        let op = r.u8()?;
        let kind = kind_from_u8(r.u8()?)?;
        let pos = r.coords()?;
        let site = SiteKey { kind, pos };
        let action = match op {
            0 => Self::Unpin {
                site,
                at_ms: r.u64()?,
            },
            1 => {
                let label = match r.u8()? {
                    0 => None,
                    1 => Some(r.str()?.to_owned()),
                    _ => return Err("路标标签标志无效".into()),
                };
                Self::Pin {
                    site,
                    label,
                    at_ms: r.u64()?,
                }
            }
            _ => return Err("未知标点指令类型".into()),
        };
        if !r.is_empty() {
            return Err("标点指令存在多余字节".into());
        }
        action.validate()?;
        Ok(action)
    }

    /// 将标点指令应用到路标簿；`Pin` 会先在叠加层查找目标节点。
    pub fn apply_to_book(
        &self,
        book: &mut VeinWaypointBook,
        overlay: &OverlayLayer,
    ) -> Result<bool, String> {
        self.validate()?;
        match self {
            Self::Pin { site, label, at_ms } => {
                let node = overlay.get(site).ok_or("叠加层中未找到目标矿脉节点")?;
                match label {
                    Some(text) => {
                        book.pin_with_label(node, text.clone(), *at_ms);
                    }
                    None => {
                        book.pin_node(node, *at_ms);
                    }
                }
                Ok(true)
            }
            Self::Unpin { site, at_ms } => Ok(book.remove(site, *at_ms)),
        }
    }
}
