//! 正在挖掘的方块裂纹进度。以可选尾随扩展段（`0xA4`）随玩家路径上报与在场回执下发；
//! 未携带时输出零额外字节，旧固定样例逐字节保持不变。
use crate::{
    codec::{coords, put, Input},
    WireError,
    WireError::BadRun,
    MAX_VISIBLE_PLAYERS,
};
use mw_world::Coord;

/// 挖掘进度扩展段的前导标记（区别于 `0xA1` 运动元数据、`0xA2` 穿戴盔甲与 `0xA3` 拦回原因）。
pub const DIG_EXT_TAG: u8 = 0xA4;
/// 裂纹阶段上限（`0..=9`）。
pub const MAX_DIG_STAGE: u8 = 9;

/// 某名玩家当前正在挖掘的方块与裂纹阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DigMark {
    /// 附着空间（载具或大环）编号；主世界为 `None`。
    pub space: Option<u32>,
    /// 目标方块格坐标（64 位 `Coord`）。主世界为世界格，附着空间为局部格。
    pub cell: [Coord; 3],
    /// 裂纹阶段编号 `0..=9`。
    pub stage: u8,
}

impl DigMark {
    pub(crate) fn check(self) -> Result<Self, WireError> {
        if self.stage > MAX_DIG_STAGE {
            return Err(BadRun);
        }
        Ok(self)
    }

    fn write(self, out: &mut Vec<u8>) -> Result<(), WireError> {
        self.check()?;
        match self.space {
            None => out.push(0),
            Some(id) => {
                out.push(1);
                put(out, u64::from(id));
            }
        }
        coords(out, self.cell);
        out.push(self.stage);
        Ok(())
    }

    fn read(input: &mut Input<'_>) -> Result<Self, WireError> {
        let space = match input.byte()? {
            0 => None,
            1 => Some(u32::try_from(input.num()?).map_err(|_| BadRun)?),
            _ => return Err(BadRun),
        };
        let cell = input.coords()?;
        let stage = input.byte()?;
        Self { space, cell, stage }.check()
    }
}

/// 完整挖掘名单：玩家号升序与各自的当前挖掘目标。未在挖掘的人不在名单内。
pub type DigList = Vec<(u64, DigMark)>;

/// 上行（客户端 → 服务端）：`None` 表示不携带扩展（旧端兼容）；`Some(None)` 表示显式停挖；
/// `Some(Some(mark))` 表示正在挖 `mark`。
pub(crate) fn write_update(
    out: &mut Vec<u8>,
    dig: Option<Option<DigMark>>,
) -> Result<(), WireError> {
    let Some(update) = dig else {
        return Ok(());
    };
    out.push(DIG_EXT_TAG);
    match update {
        None => out.push(0),
        Some(mark) => {
            out.push(1);
            mark.write(out)?;
        }
    }
    Ok(())
}

/// 若下一个字节为 [`DIG_EXT_TAG`] 则解码上行挖掘更新；否则原样保留输入并返回 `Ok(None)`。
pub(crate) fn read_update_optional(
    input: &mut Input<'_>,
) -> Result<Option<Option<DigMark>>, WireError> {
    if input.0.first().copied() != Some(DIG_EXT_TAG) {
        return Ok(None);
    }
    let _ = input.byte()?;
    match input.byte()? {
        0 => Ok(Some(None)),
        1 => Ok(Some(Some(DigMark::read(input)?))),
        _ => Err(BadRun),
    }
}

/// 下行（服务端 → 客户端）：`None` 表示名单未变化，输出零字节。
pub(crate) fn write_list(out: &mut Vec<u8>, dig: Option<&DigList>) -> Result<(), WireError> {
    let Some(list) = dig else { return Ok(()) };
    if list.len() > MAX_VISIBLE_PLAYERS {
        return Err(BadRun);
    }
    out.push(DIG_EXT_TAG);
    put(out, list.len() as u64);
    let mut previous = 0;
    for &(id, mark) in list {
        if id <= previous {
            return Err(BadRun);
        }
        previous = id;
        put(out, id);
        mark.write(out)?;
    }
    Ok(())
}

/// 若下一个字节为 [`DIG_EXT_TAG`] 则解码完整挖掘名单；否则原样保留输入并返回 `Ok(None)`。
pub(crate) fn read_list_optional(input: &mut Input<'_>) -> Result<Option<DigList>, WireError> {
    if input.0.first().copied() != Some(DIG_EXT_TAG) {
        return Ok(None);
    }
    let _ = input.byte()?;
    let count = input.small()? as usize;
    if count > MAX_VISIBLE_PLAYERS {
        return Err(BadRun);
    }
    let mut list = Vec::with_capacity(count);
    let mut previous = 0;
    for _ in 0..count {
        previous = input.next_rev(previous)?;
        let mark = DigMark::read(input)?;
        list.push((previous, mark));
    }
    Ok(Some(list))
}
