//! 跨维个人绑定储物箱在玩家分片与线上编码里的持久化格式（版本 8 起追加在统计/进度账本之后）。
//!
//! 空箱时不写入尾段（分片保持版本 3 至 7，字节与此前完全一致）；
//! 非空时分片升至版本 8，写出固定 27 格物品堆并按基础堆叠上限校验。

use crate::inventory::{read_stack, write_stack};
use mw_items::{BoundChest, ItemRegistry, BOUND_CHEST_SLOTS};
use mw_save::{Reader, Writer};

/// 独立编码辅助的字节上限。
pub const MAX_BOUND_BYTES: usize = 1024 * 1024;

/// 判断个人绑定箱是否为空。
pub(crate) fn is_empty(bound: &BoundChest) -> bool {
    bound.is_empty()
}

/// 写出个人绑定箱的 27 个槽位。`remaining` 是整份分片剩余的物品数据额度。
pub(crate) fn write(
    w: &mut Writer,
    reg: &ItemRegistry,
    bound: &BoundChest,
    remaining: &mut usize,
) -> Result<(), String> {
    bound.validate(reg).map_err(|e| e.to_string())?;
    w.u32(BOUND_CHEST_SLOTS as u32);
    for slot in bound.slots() {
        write_stack(w, reg, *slot, remaining)?;
    }
    Ok(())
}

/// 读出个人绑定箱的 27 个槽位并按基础堆叠上限复核。
pub(crate) fn read(
    r: &mut Reader<'_>,
    reg: &ItemRegistry,
    bound: &mut BoundChest,
) -> Result<(), String> {
    if r.u32()? as usize != BOUND_CHEST_SLOTS {
        return Err("个人绑定箱格数无效".into());
    }
    for i in 0..BOUND_CHEST_SLOTS {
        bound.inventory_mut().set(i, read_stack(r, reg)?);
    }
    bound.validate(reg).map_err(|e| e.to_string())
}

/// 将单份个人绑定箱编码为稳定线上字节（含物品键与完整附加数据）。
pub fn encode_bound_chest(reg: &ItemRegistry, bound: &BoundChest) -> Result<Vec<u8>, String> {
    let mut out = Writer::new();
    let mut remaining = MAX_BOUND_BYTES;
    write(&mut out, reg, bound, &mut remaining)?;
    let bytes = out.finish();
    if bytes.len() > MAX_BOUND_BYTES {
        return Err("个人绑定箱编码过大".into());
    }
    Ok(bytes)
}

/// 解码 [`encode_bound_chest`] 的输出，拒绝截断、超限、多余字节与非法数量。
pub fn decode_bound_chest(reg: &ItemRegistry, bytes: &[u8]) -> Result<BoundChest, String> {
    if bytes.len() > MAX_BOUND_BYTES {
        return Err("个人绑定箱编码过大".into());
    }
    let mut r = Reader::new(bytes);
    let mut bound = BoundChest::new();
    read(&mut r, reg, &mut bound)?;
    if !r.is_empty() {
        return Err("个人绑定箱编码含多余字节".into());
    }
    Ok(bound)
}
