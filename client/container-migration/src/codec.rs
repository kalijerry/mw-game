//! 箱、炉共用的稳定物品键与附加数据编码。长度取字节数，任何字段超限都中止快照。
use mw_items::{ItemData, ItemRegistry, ItemStack};
use mw_world::{take_pos, BlockPos};

/// 将长度编码为小端 `u32`；超出上限时报错。
pub fn len(n: usize) -> Result<[u8; 4], String> {
    Ok(u32::try_from(n)
        .map_err(|_| format!("长度 {n} 超出存档上限"))?
        .to_le_bytes())
}

/// 写入带小端 `u16` 字节长度前缀的 UTF-8 文本；超过 65535 字节时报错且不修改输出缓冲。
pub fn text(out: &mut Vec<u8>, value: &str, field: &str) -> Result<(), String> {
    let size = u16::try_from(value.len())
        .map_err(|_| format!("{field} 长 {} 字节，最多 65535 字节", value.len()))?;
    out.extend(size.to_le_bytes());
    out.extend(value.as_bytes());
    Ok(())
}

/// 写入单个物品槽位：空槽写空键，非空槽写稳定物品键、数量和按字典序排列的附加数据项。
pub fn slot(
    out: &mut Vec<u8>,
    stack: Option<ItemStack>,
    items: &ItemRegistry,
) -> Result<(), String> {
    let Some(s) = stack else {
        return text(out, "", "空槽");
    };
    if s.item.0 as usize >= items.len() || s.count == 0 {
        return Err("物品编号或数量无效".into());
    }
    let key = &items.get(s.item).key;
    if key.is_empty() {
        return Err("物品键为空".into());
    }
    text(out, key, "物品键")?;
    out.extend(s.count.to_le_bytes());
    let Some(id) = s.data else {
        out.extend(0u32.to_le_bytes());
        return Ok(());
    };
    let data = items.try_item_data(id).ok_or("物品数据句柄未登记")?;
    out.extend(len(data.len())?);
    for (key, value) in data.iter() {
        text(out, key, "数据键")?;
        out.extend(len(value.len())?);
        out.extend(value);
    }
    Ok(())
}

/// 容器存档载荷的顺序二进制读取器。
pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    /// 读取并消耗前 `n` 个字节。
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (bytes, rest) = self.0.split_at_checked(n).ok_or("存档被截断")?;
        self.0 = rest;
        Ok(bytes)
    }

    /// 读取小端 `u32`。
    pub fn word(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    /// 读取小端 `u64`（毫秒时钟）。
    pub fn time(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    /// 读取方块坐标。
    pub fn pos(&mut self) -> Result<BlockPos, String> {
        take_pos(&mut self.0)
    }

    /// 读取带小端 `u16` 长度前缀的 UTF-8 文本。
    pub fn text(&mut self) -> Result<&'a str, String> {
        let n = u16::from_le_bytes(self.take(2)?.try_into().unwrap());
        std::str::from_utf8(self.take(n.into())?).map_err(|_| "文本不是有效 UTF-8".into())
    }

    /// 读取单个物品槽位；`legacy` 为真时不读取附加数据表（用于熔炉 v1）。
    pub fn slot(
        &mut self,
        items: &ItemRegistry,
        legacy: bool,
    ) -> Result<Option<ItemStack>, String> {
        let key = self.text()?;
        if key.is_empty() {
            return Ok(None);
        }
        let count = self.word()?;
        if count == 0 {
            return Err("非空槽的数量不能为零".into());
        }
        let item = items
            .id(key)
            .ok_or_else(|| format!("当前物品表没有 {key}"))?;
        let mut stack = ItemStack::new(item, count);
        if !legacy {
            let n = self.word()? as usize;
            if n > self.0.len() / 6 {
                return Err("数据项计数超出剩余长度".into());
            }
            let mut data = ItemData::new();
            for _ in 0..n {
                let k = self.text()?;
                if data
                    .last_key_value()
                    .is_some_and(|(last, _)| last.as_str() >= k)
                {
                    return Err("数据键重复或乱序".into());
                }
                let bytes = self.word()? as usize;
                data.insert(k.to_owned(), self.take(bytes)?.to_vec());
            }
            stack.data = items.intern_data(data);
        }
        Ok(Some(stack))
    }

    /// 确认输入已全部消费，无尾随多余字节。
    pub fn finish(self) -> Result<(), String> {
        if !self.0.is_empty() {
            return Err("存档末尾有多余字节".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_limit_round_trips_the_last_complete_codepoint() {
        let value = format!("{}汉", "a".repeat(65532));
        let mut out = Vec::new();
        text(&mut out, &value, "name").unwrap();
        let mut r = Reader(&out);
        assert_eq!(r.text().unwrap(), value);
        r.finish().unwrap();
        let n = out.len();
        assert!(text(&mut out, &format!("a{value}"), "name").is_err());
        assert_eq!(out.len(), n);
    }
}
