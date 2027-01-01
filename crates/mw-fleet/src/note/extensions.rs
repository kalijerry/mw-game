//! 载具附加数据的扩展区。跳过完整的带长度块，避免把二进制负载内的标签认成独立扩展。
use super::{LOOSE_TAG, MARK, NOTE_VERSION};
use mw_save::Reader;

/// 无长度的旧标记、任意未知前后缀均可与带长度的扩展共存。
pub(crate) fn position(ext: &[u8], tag: &[u8]) -> Option<usize> {
    let mut i = 0;
    while i < ext.len() {
        i += ext[i..].iter().position(|&b| b == b'm')?;
        let tail = &ext[i..];
        if tail.starts_with(tag) {
            return Some(i);
        }
        if tail.starts_with(LOOSE_TAG) {
            i += LOOSE_TAG.len();
        } else {
            i += block_len(tail).unwrap_or(1);
        }
    }
    None
}

fn block_len(tail: &[u8]) -> Option<usize> {
    let rest = tail.strip_prefix(b"mw:")?;
    // 允许版本后缀和分隔符，不把后一个标签的冒号拼进不完整的名字。
    let n = rest
        .iter()
        .position(|&b| !b.is_ascii_graphic() || b == b':')?;
    if n == 0 || rest[n] != 0 {
        return None;
    }
    let body = Reader::new(&rest[n + 1..]).bytes().ok()?;
    Some(3 + n + 1 + 4 + body.len())
}

/// 覆写已认领的空间时只借用 V2 尾部，跳过姿态、进水和车轮，避免每次保存分配后立即丢弃。
pub(super) fn borrowed(bytes: &[u8]) -> Option<&[u8]> {
    let mut header = Reader::new(bytes);
    if header.str().ok()? != MARK || header.u8().ok()? != NOTE_VERSION {
        return None;
    }
    // 长度前缀、标记、版本、朝向、13 个姿态分量、时刻。
    let tail = bytes.get(4 + MARK.len() + 2 + 13 * 8 + 8..)?;
    let dim = Reader::new(tail).bytes().ok()?;
    // 维度、三根操作杆、两个标记，然后依次跳过舱水和车轮。
    let mut rest = tail.get(4 + dim.len() + 3 * 4 + 2..)?;
    for item_size in [4, 3 * 4 + 4 * 4 + 1] {
        let count = Reader::new(rest).u32().ok()? as usize;
        rest = rest.get(count.checked_mul(item_size)?.checked_add(4)?..)?;
    }
    let mut reader = Reader::new(rest);
    let ext = reader.bytes().ok()?;
    reader.is_empty().then_some(ext)
}
