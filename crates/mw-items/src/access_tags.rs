//! 冒险模式物品方块白名单标签（`CanDestroy` / `CanPlaceOn`）的规范编解码与查询。

use crate::item::{ItemRegistry, ItemStack};

/// 允许破坏目标方块的附加数据键。
pub const CAN_DESTROY_KEY: &str = "can_destroy";

/// 允许放置于目标方块表面的附加数据键。
pub const CAN_PLACE_ON_KEY: &str = "can_place_on";

/// 单个白名单最多登记的方块条目数。
pub const MAX_ALLOWLIST_ENTRIES: usize = 64;

/// 单个方块稳定标识的最大字节数。
pub const MAX_ALLOWLIST_ID_LEN: usize = 128;

/// 将稳定方块标识规范化（缺省命名空间补 `base:`）。
#[must_use]
pub fn normalize_block_id(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.contains(':') {
        trimmed.to_ascii_lowercase()
    } else {
        format!("base:{}", trimmed.to_ascii_lowercase())
    }
}

fn is_valid_block_id(id: &str) -> bool {
    let Some((ns, path)) = id.split_once(':') else {
        return false;
    };
    !ns.is_empty()
        && !path.is_empty()
        && !path.contains(':')
        && id.len() <= MAX_ALLOWLIST_ID_LEN
        && id.bytes().all(|b| {
            b.is_ascii_lowercase()
                || b.is_ascii_digit()
                || matches!(b, b':' | b'_' | b'-' | b'.' | b'/')
        })
}

/// 将一组方块名编码为确定性（排序、去重、`\n` 分隔）的字节串。
pub fn encode_allowlist(blocks: &[&str]) -> Result<Vec<u8>, String> {
    let mut normalized = Vec::with_capacity(blocks.len());
    for raw in blocks {
        let id = normalize_block_id(raw);
        if !is_valid_block_id(&id) {
            return Err(format!("无效的白名单方块标识: {raw}"));
        }
        normalized.push(id);
    }
    normalized.sort();
    normalized.dedup();
    if normalized.len() > MAX_ALLOWLIST_ENTRIES {
        return Err(format!("白名单条目超限（最多 {MAX_ALLOWLIST_ENTRIES} 项）"));
    }
    Ok(normalized.join("\n").into_bytes())
}

/// 解码由 [`encode_allowlist`] 产出的白名单字节串。
pub fn decode_allowlist(bytes: &[u8]) -> Result<Vec<String>, String> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "白名单编码非有效 UTF-8".to_owned())?;
    let mut out = Vec::new();
    for (i, line) in text.split('\n').enumerate() {
        if i >= MAX_ALLOWLIST_ENTRIES {
            return Err(format!("白名单条目超限（最多 {MAX_ALLOWLIST_ENTRIES} 项）"));
        }
        let id = normalize_block_id(line);
        if !is_valid_block_id(&id) {
            return Err(format!("白名单包含无效方块标识: {line}"));
        }
        out.push(id);
    }
    out.sort();
    out.dedup();
    if out.len() > MAX_ALLOWLIST_ENTRIES {
        return Err(format!("白名单条目超限（最多 {MAX_ALLOWLIST_ENTRIES} 项）"));
    }
    Ok(out)
}

/// 判断字节串编码的白名单是否包含指定方块名（忽略默认 `base:` 前缀差异）。
#[must_use]
pub fn allowlist_contains(bytes: &[u8], block: &str) -> bool {
    let target = normalize_block_id(block);
    decode_allowlist(bytes).is_ok_and(|list| list.iter().any(|entry| entry == &target))
}

impl ItemRegistry {
    /// 查询物品堆的 `CanDestroy` 白名单；无标签或为空时返回空数组。
    pub fn can_destroy_list(&self, stack: ItemStack) -> Vec<String> {
        self.entry(stack, CAN_DESTROY_KEY)
            .and_then(|bytes| decode_allowlist(&bytes).ok())
            .unwrap_or_default()
    }

    /// 查询物品堆的 `CanPlaceOn` 白名单；无标签或为空时返回空数组。
    pub fn can_place_on_list(&self, stack: ItemStack) -> Vec<String> {
        self.entry(stack, CAN_PLACE_ON_KEY)
            .and_then(|bytes| decode_allowlist(&bytes).ok())
            .unwrap_or_default()
    }

    /// 判断手持物品在冒险模式下是否允许破坏 `block`。
    #[must_use]
    pub fn can_destroy(&self, stack: ItemStack, block: &str) -> bool {
        self.entry(stack, CAN_DESTROY_KEY)
            .is_some_and(|bytes| allowlist_contains(&bytes, block))
    }

    /// 判断手持物品在冒险模式下是否允许放置在 `block` 上。
    #[must_use]
    pub fn can_place_on(&self, stack: ItemStack, block: &str) -> bool {
        self.entry(stack, CAN_PLACE_ON_KEY)
            .is_some_and(|bytes| allowlist_contains(&bytes, block))
    }

    /// 返回写入 `CanDestroy` 白名单的新物品堆；传空切片时移除标签。
    pub fn with_can_destroy(&self, stack: ItemStack, blocks: &[&str]) -> Result<ItemStack, String> {
        let val = if blocks.is_empty() {
            None
        } else {
            Some(encode_allowlist(blocks)?)
        };
        Ok(self.with_entry(stack, CAN_DESTROY_KEY, val))
    }

    /// 返回写入 `CanPlaceOn` 白名单的新物品堆；传空切片时移除标签。
    pub fn with_can_place_on(
        &self,
        stack: ItemStack,
        blocks: &[&str],
    ) -> Result<ItemStack, String> {
        let val = if blocks.is_empty() {
            None
        } else {
            Some(encode_allowlist(blocks)?)
        };
        Ok(self.with_entry(stack, CAN_PLACE_ON_KEY, val))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_roundtrip_normalizes_and_dedups() {
        let bytes = encode_allowlist(&["stone", "base:iron_ore", "BASE:STONE"]).unwrap();
        assert_eq!(
            decode_allowlist(&bytes).unwrap(),
            vec!["base:iron_ore".to_owned(), "base:stone".to_owned()]
        );
        assert!(allowlist_contains(&bytes, "stone"));
        assert!(allowlist_contains(&bytes, "base:iron_ore"));
        assert!(!allowlist_contains(&bytes, "base:dirt"));
    }

    #[test]
    fn allowlist_rejects_invalid_and_oversized_entries() {
        assert!(encode_allowlist(&[""]).is_err());
        assert!(encode_allowlist(&["base:stone:extra"]).is_err());
        assert!(encode_allowlist(&["bad block"]).is_err());
        assert!(encode_allowlist(&["base:stone\nbase:dirt"]).is_err());
        let too_many: Vec<String> = (0..=MAX_ALLOWLIST_ENTRIES)
            .map(|i| format!("base:b{i}"))
            .collect();
        let refs: Vec<&str> = too_many.iter().map(String::as_str).collect();
        assert!(encode_allowlist(&refs).is_err());
        let dup_lines = vec!["base:stone"; MAX_ALLOWLIST_ENTRIES + 1].join("\n");
        assert!(decode_allowlist(dup_lines.as_bytes()).is_err());
        assert!(decode_allowlist(&[0xff]).is_err());
    }
}
