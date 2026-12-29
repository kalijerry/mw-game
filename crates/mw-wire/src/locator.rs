//! 玩家方位指示条规则与服务端隐匿名单。以可选尾随扩展段（`0xA5`）随在场回执下发；
//! 未携带时输出零额外字节，旧固定样例逐字节保持不变。
use crate::{
    codec::{put, Input},
    WireError,
    WireError::BadRun,
    MAX_VISIBLE_PLAYERS,
};

/// 方位指示条扩展段的前导标记（区别于 `0xA1`–`0xA4`）。
pub const LOCATOR_EXT_TAG: u8 = 0xA5;

/// 服务端权威下发的方位指示条开关与隐匿玩家编号（按编号升序去重）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocatorState {
    /// 当前维度世界规则 `locatorBar` 是否开启。
    pub enabled: bool,
    /// 服务端判定应在方位指示条上隐匿的玩家编号（升序去重，如潜行/隐身/佩戴头颅）。
    pub hidden: Vec<u64>,
}

impl Default for LocatorState {
    fn default() -> Self {
        Self {
            enabled: true,
            hidden: Vec::new(),
        }
    }
}

pub(crate) fn write(out: &mut Vec<u8>, state: Option<&LocatorState>) -> Result<(), WireError> {
    let Some(state) = state else { return Ok(()) };
    if state.hidden.len() > MAX_VISIBLE_PLAYERS {
        return Err(BadRun);
    }
    out.push(LOCATOR_EXT_TAG);
    out.push(u8::from(state.enabled));
    put(out, state.hidden.len() as u64);
    let mut previous = 0;
    for &id in &state.hidden {
        if id <= previous {
            return Err(BadRun);
        }
        previous = id;
        put(out, id);
    }
    Ok(())
}

/// 若下一个字节为 [`LOCATOR_EXT_TAG`] 则解码方位条状态；否则原样保留输入并返回 `Ok(None)`。
pub(crate) fn read_optional(input: &mut Input<'_>) -> Result<Option<LocatorState>, WireError> {
    if input.0.first().copied() != Some(LOCATOR_EXT_TAG) {
        return Ok(None);
    }
    let _ = input.byte()?;
    let enabled = match input.byte()? {
        0 => false,
        1 => true,
        _ => return Err(BadRun),
    };
    let count = input.small()? as usize;
    if count > MAX_VISIBLE_PLAYERS {
        return Err(BadRun);
    }
    let mut hidden = Vec::with_capacity(count);
    let mut previous = 0;
    for _ in 0..count {
        previous = input.next_rev(previous)?;
        hidden.push(previous);
    }
    Ok(Some(LocatorState { enabled, hidden }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_validation() {
        let mut buf = Vec::new();
        write(&mut buf, None).unwrap();
        assert!(buf.is_empty());

        let state = LocatorState {
            enabled: false,
            hidden: vec![3, 9, 42],
        };
        write(&mut buf, Some(&state)).unwrap();
        let mut input = Input::new(&buf).unwrap();
        assert_eq!(read_optional(&mut input).unwrap(), Some(state));
        input.end().unwrap();

        let bad_order = LocatorState {
            enabled: true,
            hidden: vec![5, 5],
        };
        assert_eq!(write(&mut Vec::new(), Some(&bad_order)), Err(BadRun));
    }
}
