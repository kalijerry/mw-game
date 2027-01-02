//! 造型同步单人事件、可见集合快照与 `0xA6` 扩展段编解码。
use super::{OutfitRef, MAX_WARDROBE_EVENT_BYTES, WARDROBE_EXT_TAG, WARDROBE_VERSION};
use crate::{
    codec::{put, Input},
    WireError,
    WireError::{BadRun, TooLarge},
    MAX_VISIBLE_PLAYERS,
};

/// 服务端签发的单人造型事件（身份、加入代号与序号均由权威端填写）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WardrobeEvent {
    /// 消息协议版本，固定为 [`WARDROBE_VERSION`]。
    pub version: u8,
    /// 服务端认证的玩家编号（大于 0）。
    pub player: u64,
    /// 本次加入分配的单调不复用代号（从 1 开始）。
    pub join: u64,
    /// 本次加入内的造型修订序号（初始为 0，变更时递增，不回绕）。
    pub seq: u64,
    /// 当前分享的造型；`None` 表示未分享或已撤销。
    pub look: Option<OutfitRef>,
}

impl WardrobeEvent {
    fn write_body(&self, out: &mut Vec<u8>) -> Result<(), WireError> {
        if self.version != WARDROBE_VERSION || self.player == 0 || self.join == 0 {
            return Err(BadRun);
        }
        let start = out.len();
        out.push(self.version);
        put(out, self.player);
        put(out, self.join);
        put(out, self.seq);
        match &self.look {
            None => out.push(0),
            Some(look) => {
                out.push(1);
                look.write(out)?;
            }
        }
        let len = out.len() - start;
        if len > MAX_WARDROBE_EVENT_BYTES {
            return Err(TooLarge(len));
        }
        Ok(())
    }

    fn read_body(input: &mut Input<'_>) -> Result<Self, WireError> {
        let before = input.0.len();
        let version = input.byte()?;
        if version != WARDROBE_VERSION {
            return Err(BadRun);
        }
        let player = input.next_rev(0)?;
        let join = input.next_rev(0)?;
        let seq = input.num()?;
        let look = match input.byte()? {
            0 => None,
            1 => Some(OutfitRef::read(input)?),
            _ => return Err(BadRun),
        };
        let used = before - input.0.len();
        if used > MAX_WARDROBE_EVENT_BYTES {
            return Err(TooLarge(used));
        }
        Ok(Self {
            version,
            player,
            join,
            seq,
            look,
        })
    }

    /// 编码单人造型事件，超过 [`MAX_WARDROBE_EVENT_BYTES`] 时拒收。
    pub fn encode(&self) -> Result<Vec<u8>, WireError> {
        let mut out = Vec::with_capacity(64);
        self.write_body(&mut out)?;
        Ok(out)
    }

    /// 解码单人造型事件，先校验字节上限并拒绝尾随字节。
    pub fn decode(raw: &[u8]) -> Result<Self, WireError> {
        if raw.is_empty() {
            return Err(WireError::Truncated);
        }
        if raw.len() > MAX_WARDROBE_EVENT_BYTES {
            return Err(TooLarge(raw.len()));
        }
        let mut input = Input::new(raw)?;
        let ev = Self::read_body(&mut input)?;
        input.end()?;
        Ok(ev)
    }
}

/// 面向观察者的造型集合：完整快照替换可见集合，增量事件只更新匹配加入代号的更高序号条目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WardrobeSnapshot {
    /// `true` 表示完整替换当前可见集合；`false` 表示增量更新。
    pub full: bool,
    /// 按玩家编号严格升序排列的造型事件列表。
    pub entries: Vec<WardrobeEvent>,
}

impl WardrobeSnapshot {
    /// 编码快照载荷（供独立快照请求 `MWV4` 使用）。
    pub fn encode_snapshot(&self) -> Result<Vec<u8>, WireError> {
        let mut out = Vec::new();
        write_body(&mut out, self)?;
        Ok(out)
    }

    /// 解码快照载荷，拒绝超量条目、乱序玩家编号与尾随字节。
    pub fn decode_snapshot(raw: &[u8]) -> Result<Self, WireError> {
        let mut input = Input::new(raw)?;
        let snap = read_body(&mut input)?;
        input.end()?;
        Ok(snap)
    }
}

fn write_body(out: &mut Vec<u8>, snap: &WardrobeSnapshot) -> Result<(), WireError> {
    if snap.entries.len() > MAX_VISIBLE_PLAYERS {
        return Err(BadRun);
    }
    out.push(u8::from(snap.full));
    put(out, snap.entries.len() as u64);
    let mut previous = 0;
    for entry in &snap.entries {
        if entry.player <= previous {
            return Err(BadRun);
        }
        previous = entry.player;
        entry.write_body(out)?;
    }
    Ok(())
}

fn read_body(input: &mut Input<'_>) -> Result<WardrobeSnapshot, WireError> {
    let full = match input.byte()? {
        0 => false,
        1 => true,
        _ => return Err(BadRun),
    };
    let count = input.small()? as usize;
    if count > MAX_VISIBLE_PLAYERS {
        return Err(BadRun);
    }
    let mut entries = Vec::with_capacity(count);
    let mut previous = 0;
    for _ in 0..count {
        let entry = WardrobeEvent::read_body(input)?;
        if entry.player <= previous {
            return Err(BadRun);
        }
        previous = entry.player;
        entries.push(entry);
    }
    Ok(WardrobeSnapshot { full, entries })
}

pub(crate) fn write(out: &mut Vec<u8>, snap: Option<&WardrobeSnapshot>) -> Result<(), WireError> {
    let Some(snap) = snap else { return Ok(()) };
    out.push(WARDROBE_EXT_TAG);
    write_body(out, snap)
}

/// 若下一个字节为 [`WARDROBE_EXT_TAG`] 则解码造型快照；否则原样保留输入并返回 `Ok(None)`。
pub(crate) fn read_optional(input: &mut Input<'_>) -> Result<Option<WardrobeSnapshot>, WireError> {
    if input.0.first().copied() != Some(WARDROBE_EXT_TAG) {
        return Ok(None);
    }
    let _ = input.byte()?;
    read_body(input).map(Some)
}
