//! `chests` 域 v4 字节编码，与客户端现行写法逐字节一致。
//!
//! 头为 `版本 u8、记录数 u32`，按坐标升序写记录：三个坐标（格式见 `mw-coord`）、格数 `u32`（1 至 1024）、
//! 容量字 `u32`（见 [`Chest::cap_word`]，抽屉柜用），再按索引写各槽（见 `wire`）；
//! 记着配方的合成器在容量字里带一个标记位，槽之后是那份配方。
//! 旧版槽依赖历史物品表，由宿主迁移后再交给本模块，这里只读 v4。

use crate::convert::MEMORY_FLAG;
use crate::wire::{len, memory, slot, Reader};
use crate::{Chest, Containers, MAX_SLOTS};
use mw_runtime::{put3, Coord};

/// 当前写出的版本（v5 在合成器配方记录末尾追加 `disabled: u16` 槽位禁用掩码；兼容读 v4）。
pub const VERSION: u8 = 5;

impl Containers {
    /// 编码全部容器。任何字段超限整批报错，不截断。
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let records = self.encode_records()?;
        let mut out = vec![VERSION];
        out.extend(len(records.len())?);
        for (_, record) in records {
            out.extend(record);
        }
        Ok(out)
    }

    /// 逐箱编码，按坐标升序；分页存档按坐标归页。
    #[allow(clippy::type_complexity)]
    pub fn encode_records(&self) -> Result<Vec<([Coord; 3], Vec<u8>)>, String> {
        let mut records = Vec::new();
        for (pos, chest) in self.iter().filter(|(_, c)| !c.is_furnace()) {
            let mut out = Vec::new();
            put3(&mut out, *pos);
            if !(1..=MAX_SLOTS as usize).contains(&chest.slots.len()) {
                return Err(format!("chests {pos:?} 格数不合理"));
            }
            out.extend(len(chest.slots.len())?);
            let flag = chest.memory().map_or(0, |_| MEMORY_FLAG);
            out.extend((chest.cap_word() | flag).to_le_bytes());
            for (i, s) in chest.keyed().iter().enumerate() {
                slot(&mut out, s).map_err(|e| format!("chests {pos:?} 槽 {i}：{e}"))?;
            }
            if let Some(m) = chest.memory() {
                memory(&mut out, m).map_err(|e| format!("chests {pos:?}：{e}"))?;
            }
            records.push((*pos, out));
        }
        Ok(records)
    }

    /// 解码 v4，物品名在本表找不到、数据乱序、重复坐标、截断或多余字节都报错。
    pub fn decode(
        bytes: &[u8],
        items: std::sync::Arc<mw_items::ItemRegistry>,
    ) -> Result<Self, String> {
        let mut r = Reader(bytes);
        let v = r.take(1)?[0];
        if v != 4 && v != VERSION {
            return Err(format!("不支持的版本 {v}"));
        }
        let mut out = Containers::new(items);
        for _ in 0..r.word()? {
            let pos = r.pos()?;
            let n = r.word()?;
            let cap = r.word()?;
            if out.contains(pos) {
                return Err(format!("重复位置 {pos:?}"));
            }
            if !(1..=MAX_SLOTS).contains(&n) || n as usize > r.0.len() / 2 {
                return Err(format!("{pos:?} 格数不合理或数据被截断"));
            }
            let word = cap & !MEMORY_FLAG;
            let mut chest = Chest::new(n as usize, out.items().clone()).with_cap_word(word);
            for i in 0..n as usize {
                let read = r.slot().map_err(|e| format!("{pos:?} 槽 {i}：{e}"))?;
                let Some((key, count)) = read else { continue };
                let stack = out
                    .stack_of(&key, count)
                    .ok_or_else(|| format!("{pos:?} 槽 {i}：当前物品表没有 {}", key.item))?;
                chest.slots[i] = Some(stack);
            }
            if cap & MEMORY_FLAG != 0 {
                chest.memory = Some(Box::new(r.memory(v)?));
            }
            out.restore(pos, chest);
        }
        r.finish()?;
        Ok(out)
    }
}
