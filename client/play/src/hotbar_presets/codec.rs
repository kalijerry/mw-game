//! 快捷栏预设的确定性行格式编解码与严格有界校验。

use super::{
    HotbarPresets, PresetSlot, MAX_ITEM_KEY_BYTES, MAX_PRESET_DATA_BYTES, MAX_PRESET_DATA_FIELDS,
    MAX_PRESET_FILE_BYTES, PRESET_COUNT, PRESET_HEADER,
};
use mw_items::player::HOTBAR;
use mw_items::{ItemData, ItemRegistry, ItemStack};
use std::collections::BTreeMap;

impl HotbarPresets {
    /// 编码为有界文本格式（每行一条非空槽位，含版本头）。
    pub fn encode(&self) -> Result<String, String> {
        let mut out = String::from(PRESET_HEADER);
        out.push('\n');
        for (pi, bar) in self.presets.iter().enumerate() {
            for (si, entry) in bar.iter().enumerate() {
                let Some(slot) = entry else { continue };
                validate_slot(slot)?;
                out.push_str(&format!("{pi}\t{si}\t{}\t{}", slot.count, slot.item));
                if let Some(map) = &slot.data {
                    if !map.is_empty() {
                        out.push('\t');
                        for (idx, (k, v)) in map.iter().enumerate() {
                            if idx > 0 {
                                out.push(';');
                            }
                            out.push_str(&hex(k.as_bytes()));
                            out.push('=');
                            out.push_str(v);
                        }
                    }
                }
                out.push('\n');
                if out.len() > MAX_PRESET_FILE_BYTES {
                    return Err("预设数据超出体积上限".into());
                }
            }
        }
        Ok(out)
    }

    /// 带严格有界校验的解码：超长、错版本头、越界索引/数量或畸形十六进制一律拒绝。
    pub fn decode(text: &str) -> Result<Self, String> {
        if text.len() > MAX_PRESET_FILE_BYTES {
            return Err("预设文件超出体积上限".into());
        }
        let mut lines = text.lines();
        let header = lines.next().unwrap_or_default().trim();
        if header != PRESET_HEADER {
            return Err("不支持的预设文件格式或版本".into());
        }
        let mut out = Self::empty();
        for (ln, raw) in lines.enumerate() {
            let line = raw.trim_end();
            if line.is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if !matches!(parts.len(), 4 | 5) {
                return Err(format!("预设第 {} 行字段数无效", ln + 2));
            }
            let pi: usize = parts[0]
                .parse()
                .map_err(|_| format!("预设第 {} 行预设索引无效", ln + 2))?;
            let si: usize = parts[1]
                .parse()
                .map_err(|_| format!("预设第 {} 行槽位索引无效", ln + 2))?;
            if pi >= PRESET_COUNT || si >= HOTBAR {
                return Err(format!("预设第 {} 行索引越界", ln + 2));
            }
            let count: u32 = parts[2]
                .parse()
                .map_err(|_| format!("预设第 {} 行数量无效", ln + 2))?;
            let item = parts[3].to_owned();
            let data = if parts.len() == 5 && !parts[4].is_empty() {
                let mut map = BTreeMap::new();
                for pair in parts[4].split(';') {
                    let (kh, vh) = pair
                        .split_once('=')
                        .ok_or_else(|| format!("预设第 {} 行附加数据格式无效", ln + 2))?;
                    let kb = unhex(kh)
                        .ok_or_else(|| format!("预设第 {} 行附加数据键编码无效", ln + 2))?;
                    let key = String::from_utf8(kb)
                        .map_err(|_| format!("预设第 {} 行附加数据键非 UTF-8", ln + 2))?;
                    if map.insert(key, vh.to_owned()).is_some() {
                        return Err(format!("预设第 {} 行附加数据键重复", ln + 2));
                    }
                }
                Some(map)
            } else {
                None
            };
            let slot = PresetSlot { item, count, data };
            validate_slot(&slot).map_err(|e| format!("预设第 {} 行无效：{e}", ln + 2))?;
            out.presets[pi][si] = Some(slot);
        }
        Ok(out)
    }
}

/// 校验单个预设槽的键名长度、非零数量与附加数据上限。
pub fn validate_slot(slot: &PresetSlot) -> Result<(), String> {
    if slot.item.is_empty()
        || slot.item.len() > MAX_ITEM_KEY_BYTES
        || slot
            .item
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err("物品键名非法".into());
    }
    if slot.count == 0 {
        return Err("物品数量须大于 0".into());
    }
    if let Some(map) = &slot.data {
        if map.len() > MAX_PRESET_DATA_FIELDS {
            return Err("附加数据键数超限".into());
        }
        let mut total_bytes = 0usize;
        for (k, v) in map {
            if k.is_empty() || k.len() > 64 {
                return Err("附加数据键名非法".into());
            }
            let bytes = unhex(v).ok_or_else(|| "附加数据须为有效十六进制".to_owned())?;
            total_bytes = total_bytes.saturating_add(bytes.len());
            if total_bytes > MAX_PRESET_DATA_BYTES {
                return Err("附加数据总字节超限".into());
            }
        }
    }
    Ok(())
}

/// 将物品栈编码为有界预设槽。
pub fn encode_slot(reg: &ItemRegistry, st: ItemStack) -> Option<PresetSlot> {
    let key = reg.get(st.item).key.clone();
    if st.count == 0 || key.is_empty() || key.len() > MAX_ITEM_KEY_BYTES {
        return None;
    }
    let data = st.data.and_then(|d| reg.try_item_data(d)).and_then(|map| {
        if map.len() > MAX_PRESET_DATA_FIELDS {
            return None;
        }
        let total: usize = map.values().map(Vec::len).sum();
        if total > MAX_PRESET_DATA_BYTES {
            return None;
        }
        Some(map.iter().map(|(k, v)| (k.clone(), hex(v))).collect())
    });
    Some(PresetSlot {
        item: key,
        count: st.count,
        data,
    })
}

/// 将预设槽解码为运行期物品栈（未知物品返回 `None`，数量钳制到 `1..=max_stack`）。
pub fn decode_slot(reg: &ItemRegistry, slot: &PresetSlot) -> Option<ItemStack> {
    validate_slot(slot).ok()?;
    let id = reg.id(&slot.item)?;
    let count = slot.count.min(reg.max_stack(id)).max(1);
    let data = match &slot.data {
        Some(map) => {
            let mut decoded = ItemData::new();
            for (k, v) in map {
                decoded.insert(k.clone(), unhex(v)?);
            }
            reg.intern_data(decoded)
        }
        None => None,
    };
    Some(ItemStack {
        item: id,
        count,
        data,
    })
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(DIGITS[usize::from(b >> 4)] as char);
        out.push(DIGITS[usize::from(b & 15)] as char);
    }
    out
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}
