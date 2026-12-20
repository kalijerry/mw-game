//! 维度作用域：`DimensionId` 的线上形式加单调递增的 `dim_epoch`。
//!
//! 依赖方向：`mw-wire` 只依赖 `mw-world`，不认识 `mw-worldgen`。这里的 [`WireDim`] 与
//! `mw_worldgen::DimensionId` 使用同一文法（`<命名空间>:<名称>`，两段非空且只含 `[a-z0-9_]`），
//! 由持有两个类型的网络层在边界处用 `as_str` 互转，任何一侧都不反向依赖另一侧。
//!
//! 作用域在请求里紧跟票据，在回复里位于回复体之前，编码为
//! `维度标识长度 u8 · 维度标识 · dim_epoch u64（小端）`。`dim_epoch` 从 1 起，换维时加一。
use crate::{
    seal, try_seal, Kind, WireError,
    WireError::{BadRun, Truncated},
    WIRE_VERSION,
};

/// 主维度标识，与 `mw_worldgen::MAIN_ID` 相同。
pub const MAIN_DIMENSION: &str = "base:overworld";
/// 维度标识的最大字节数。
pub const MAX_DIMENSION_LEN: usize = 64;
/// 首个有效 `dim_epoch`。0 保留为“未入场”，永不被接受。
pub const FIRST_EPOCH: u64 = 1;

/// 线上维度标识，构造时校验文法。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WireDim(String);

impl WireDim {
    pub fn parse(text: &str) -> Result<Self, WireError> {
        let part = |p: &str| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        };
        match text.split_once(':') {
            Some((ns, name)) if text.len() <= MAX_DIMENSION_LEN && part(ns) && part(name) => {
                Ok(Self(text.to_owned()))
            }
            _ => Err(BadRun),
        }
    }
    pub fn main() -> Self {
        Self(MAIN_DIMENSION.to_owned())
    }
    pub fn is_main(&self) -> bool {
        self.0 == MAIN_DIMENSION
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 一次请求或回复所属的维度与时代。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DimScope {
    pub dim: WireDim,
    pub epoch: u64,
}

/// 收到的作用域与本端当前作用域的关系。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeCheck {
    /// 同维度同时代。
    Current,
    /// `dim_epoch` 低于当前：切维前发出或迟到的包，写请求不得执行，读回复须丢弃。
    Late,
    /// `dim_epoch` 高于当前：本端尚未得知换维，须先取得“维度已变”消息。
    Ahead,
    /// 时代相同但维度不同，或时代为 0：协议违例。
    Invalid,
}

impl DimScope {
    pub fn new(dim: WireDim, epoch: u64) -> Self {
        Self { dim, epoch }
    }
    /// 入场前的默认作用域：主维度，首个时代。
    pub fn initial() -> Self {
        Self::new(WireDim::main(), FIRST_EPOCH)
    }
    /// 下一个时代，换到 `dim`。时代耗尽返回 `None`。
    pub fn advance(&self, dim: WireDim) -> Option<Self> {
        Some(Self::new(dim, self.epoch.checked_add(1)?))
    }
    /// 把 `incoming` 与自己（当前作用域）比较。
    pub fn check(&self, incoming: &Self) -> ScopeCheck {
        if incoming.epoch < FIRST_EPOCH {
            return ScopeCheck::Invalid;
        }
        match incoming.epoch.cmp(&self.epoch) {
            std::cmp::Ordering::Less => ScopeCheck::Late,
            std::cmp::Ordering::Greater => ScopeCheck::Ahead,
            std::cmp::Ordering::Equal if incoming.dim == self.dim => ScopeCheck::Current,
            std::cmp::Ordering::Equal => ScopeCheck::Invalid,
        }
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.encoded_len());
        self.encode_into(&mut out);
        out
    }
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        out.push(self.dim.0.len() as u8);
        out.extend_from_slice(self.dim.0.as_bytes());
        out.extend(self.epoch.to_le_bytes());
    }
    pub fn encoded_len(&self) -> usize {
        1 + self.dim.0.len() + 8
    }
    /// 由已读到的内容解码，并消耗它们。
    pub fn decode_from(input: &mut &[u8]) -> Result<Self, WireError> {
        let len = *input.first().ok_or(Truncated)? as usize;
        if len > MAX_DIMENSION_LEN {
            return Err(BadRun);
        }
        let (body, rest) = input[1..].split_at_checked(len + 8).ok_or(Truncated)?;
        let (name, epoch) = body.split_at(len);
        let dim = WireDim::parse(std::str::from_utf8(name).map_err(|_| BadRun)?)?;
        let epoch = u64::from_le_bytes(epoch.try_into().map_err(|_| Truncated)?);
        if epoch < FIRST_EPOCH {
            return Err(BadRun);
        }
        *input = rest;
        Ok(Self { dim, epoch })
    }
    /// 必须恰好用尽 `bytes`。
    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        let mut rest = bytes;
        let scope = Self::decode_from(&mut rest)?;
        if rest.is_empty() {
            Ok(scope)
        } else {
            Err(BadRun)
        }
    }
}

/// 服务端发出的“维度已变”消息：玩家当前维度与新时代。接收端据此设置作用域并清空该维度的客户端缓存。
pub fn seal_dim_changed(scope: &DimScope) -> Vec<u8> {
    seal(WIRE_VERSION, Kind::DimChanged, &scope.encode())
}

pub fn try_seal_dim_changed(scope: &DimScope) -> Result<Vec<u8>, WireError> {
    try_seal(WIRE_VERSION, Kind::DimChanged, &scope.encode())
}

pub fn open_dim_changed(frame: &[u8]) -> Result<DimScope, WireError> {
    let (_, kind, payload) = crate::open(frame)?;
    if kind != Kind::DimChanged {
        return Err(WireError::BadKind(kind.tag()));
    }
    DimScope::decode(payload)
}
