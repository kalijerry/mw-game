//! 持久编号地图仓库：按编号集中管理所有地图画，支持复制共享、制图台放大、玻璃板锁定与整体存取。

use crate::sheet::MapSheet;
use mw_coord::Coord;
use std::collections::BTreeMap;

const STORE_MAGIC: [u8; 4] = *b"MWMD";
const STORE_VERSION: u8 = 1;
/// 单仓库允许保存的编号地图上限，防止异常存档或刷图造成内存膨胀。
pub const MAX_SHEETS: usize = 4096;

/// 全部持久编号地图物品的容器。复制分身共享同一编号，因此所有持有者自动看到动态更新。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapSheetStore {
    next_id: u64,
    sheets: BTreeMap<u64, MapSheet>,
}

impl Default for MapSheetStore {
    fn default() -> Self {
        Self {
            next_id: 1,
            sheets: BTreeMap::new(),
        }
    }
}

impl MapSheetStore {
    fn allocate_id(&self) -> Result<(u64, u64), &'static str> {
        if self.sheets.len() >= MAX_SHEETS {
            return Err("地图仓库已达上限");
        }
        let id = self.next_id;
        let next = id.checked_add(1).ok_or("地图编号已耗尽")?;
        Ok((id, next))
    }

    /// 创建一张新的空白编号地图并返回其唯一编号。
    pub fn create_sheet(
        &mut self,
        dim: impl Into<String>,
        x: Coord,
        z: Coord,
        scale: u8,
    ) -> Result<u64, &'static str> {
        let (id, next) = self.allocate_id()?;
        self.next_id = next;
        self.sheets.insert(id, MapSheet::new(id, dim, x, z, scale));
        Ok(id)
    }

    /// 放入或覆盖一张地图快照（用于联机客户端缓存服务端同步过来的地图）。
    pub fn insert(&mut self, sheet: MapSheet) {
        if let Some(after) = sheet.id.checked_add(1) {
            self.next_id = self.next_id.max(after);
        }
        self.sheets.insert(sheet.id, sheet);
    }

    /// 强制设置下次分配编号（仅供边界测试使用）。
    #[cfg(test)]
    pub fn set_next_id_for_test(&mut self, next_id: u64) {
        self.next_id = next_id;
    }

    /// 读取指定编号的地图。
    pub fn get(&self, id: u64) -> Option<&MapSheet> {
        self.sheets.get(&id)
    }

    /// 可变借用指定编号的地图。
    pub fn get_mut(&mut self, id: u64) -> Option<&mut MapSheet> {
        self.sheets.get_mut(&id)
    }

    /// 当前已登记的地图数量。
    pub fn len(&self) -> usize {
        self.sheets.len()
    }

    /// 仓库是否为空。
    pub fn is_empty(&self) -> bool {
        self.sheets.is_empty()
    }

    /// 按编号迭代全部地图。
    pub fn iter(&self) -> impl Iterator<Item = (&u64, &MapSheet)> {
        self.sheets.iter()
    }

    /// 制图台「纸张放大」：生成放大一档比例的新编号地图并返回新编号。
    pub fn scale_up(&mut self, id: u64) -> Result<u64, &'static str> {
        let (next_id, after) = self.allocate_id()?;
        let source = self.sheets.get(&id).ok_or("找不到指定编号的地图")?;
        if source.locked {
            return Err("已锁定的地图不能继续放大");
        }
        let upgraded = source.scale_up(next_id).ok_or("已达最大缩放比例（1:16）")?;
        self.next_id = after;
        self.sheets.insert(next_id, upgraded);
        Ok(next_id)
    }

    /// 制图台「玻璃板锁定」：生成一份永久冻结的新编号副本并返回其编号。
    pub fn lock_copy(&mut self, id: u64) -> Result<u64, &'static str> {
        let (next_id, after) = self.allocate_id()?;
        let source = self.sheets.get(&id).ok_or("找不到指定编号的地图")?;
        if source.locked {
            return Err("地图已处于锁定状态");
        }
        let frozen = source.locked_copy(next_id);
        self.next_id = after;
        self.sheets.insert(next_id, frozen);
        Ok(next_id)
    }

    /// 序列化整座地图仓库。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(17 + self.sheets.len() * 128);
        out.extend_from_slice(&STORE_MAGIC);
        out.push(STORE_VERSION);
        out.extend_from_slice(&self.next_id.to_le_bytes());
        out.extend_from_slice(&(self.sheets.len() as u32).to_le_bytes());
        for sheet in self.sheets.values() {
            let encoded = sheet.encode();
            out.extend_from_slice(&(encoded.len() as u32).to_le_bytes());
            out.extend_from_slice(&encoded);
        }
        out
    }

    /// 从 [`Self::encode`] 字节流解码仓库；数据损坏、越界、超上限或编号倒挂时返回 `None`。
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 17 || bytes[..4] != STORE_MAGIC || bytes[4] != STORE_VERSION {
            return None;
        }
        let next_id = u64::from_le_bytes(bytes[5..13].try_into().ok()?);
        let count = u32::from_le_bytes(bytes[13..17].try_into().ok()?) as usize;
        if next_id == 0 || count > MAX_SHEETS {
            return None;
        }
        let mut pos: usize = 17;
        let mut max_id = 0u64;
        let mut sheets = BTreeMap::new();
        for _ in 0..count {
            let len_end = pos.checked_add(4)?;
            let len = u32::from_le_bytes(bytes.get(pos..len_end)?.try_into().ok()?) as usize;
            pos = len_end;
            let end = pos.checked_add(len)?;
            let slice = bytes.get(pos..end)?;
            let (sheet, used) = MapSheet::decode(slice)?;
            if used != len || sheets.contains_key(&sheet.id) {
                return None;
            }
            max_id = max_id.max(sheet.id);
            pos = end;
            sheets.insert(sheet.id, sheet);
        }
        if pos != bytes.len() || (!sheets.is_empty() && next_id <= max_id) {
            return None;
        }
        Some(Self { next_id, sheets })
    }
}
