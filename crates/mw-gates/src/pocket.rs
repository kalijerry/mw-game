//! 试验地块。真实生产记录由主世界写入，地块内部只能用虚拟物料。
use crate::codec::{put_string, Reader};
use std::collections::BTreeSet;

/// 物品来源标记，用于区分真实物与试验地块虚拟物。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// 主世界真实物品。
    Real,
    /// 试验地块内取出的虚拟物品。
    Virtual,
}

/// 带来源标记的物品堆。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stack {
    /// 物品标识。
    pub item: String,
    /// 物品数量。
    pub count: u32,
    /// 物品来源。
    pub origin: Origin,
}

/// 试验地块状态、寄存柜与真实生产解锁记录。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plot {
    inside: bool,
    locker: Vec<Stack>,
    produced: BTreeSet<String>,
}

impl Plot {
    /// 判断三维坐标 `pos` 是否落在以 `min` 为起点、边长 64 格的试验地块内。
    pub fn contains(min: [i64; 3], pos: [i64; 3]) -> bool {
        pos.into_iter()
            .zip(min)
            .all(|(p, start)| p >= start && p.abs_diff(start) < 64)
    }
    /// 返回进入地块时暂存的真实物品清单。
    pub fn locker(&self) -> &[Stack] {
        &self.locker
    }
    /// 返回当前是否处于试验地块内。
    pub fn inside(&self) -> bool {
        self.inside
    }

    /// 记录主世界真实生产过的物品；非真实、数量为 0、空标识或已记录时返回 `false`。
    pub fn record_produced(&mut self, stack: &Stack) -> bool {
        stack.origin == Origin::Real
            && stack.count > 0
            && !stack.item.is_empty()
            && self.produced.insert(stack.item.clone())
    }
    /// 判断指定物品是否已解锁为可在地块内提取的虚拟物。
    pub fn can_draw(&self, item: &str) -> bool {
        self.produced.contains(item)
    }
    /// 在地块内提取指定数量的已解锁虚拟物品；未进入、未解锁或数量为 0 时返回 `None`。
    pub fn draw(&self, item: &str, count: u32) -> Option<Stack> {
        (self.inside && self.can_draw(item) && count > 0).then(|| Stack {
            item: item.to_owned(),
            count,
            origin: Origin::Virtual,
        })
    }

    /// 进入试验地块，将背包中的真实物品移入寄存柜，保留虚拟物品。
    pub fn enter(&mut self, inv: &mut Vec<Stack>) {
        self.inside = true;
        for s in std::mem::take(inv) {
            if s.origin == Origin::Real {
                self.locker.push(s);
            } else {
                inv.push(s);
            }
        }
    }
    /// 离开试验地块，清除并返回背包中的虚拟物品，同时归还寄存柜中的真实物品。
    pub fn leave(&mut self, inv: &mut Vec<Stack>) -> Vec<Stack> {
        let mut cleared = vec![];
        for s in std::mem::take(inv) {
            if s.origin == Origin::Virtual {
                cleared.push(s);
            } else {
                inv.push(s);
            }
        }
        inv.append(&mut self.locker);
        self.inside = false;
        cleared
    }
    /// 将试验地块状态编码为版本 1 的小端字节串。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1, self.inside as u8];
        b.extend((self.locker.len() as u64).to_le_bytes());
        for s in &self.locker {
            put_string(&mut b, &s.item);
            b.extend(s.count.to_le_bytes());
        }
        b.extend((self.produced.len() as u64).to_le_bytes());
        for item in &self.produced {
            put_string(&mut b, item);
        }
        b
    }
    /// 从版本 1 小端字节串解码试验地块状态并校验寄存柜与生产记录。
    pub fn decode(b: &[u8]) -> Result<Self, &'static str> {
        let mut r = Reader::new(b)?;
        let inside = r.flag()?;
        let mut locker = vec![];
        let n = r.u64()?;
        if !inside && n != 0 {
            return Err("离开后寄存柜不为空");
        }
        for _ in 0..n {
            locker.push(Stack {
                item: r.string()?,
                count: r.u32()?,
                origin: Origin::Real,
            });
        }
        let mut produced = BTreeSet::new();
        for _ in 0..r.u64()? {
            let item = r.string()?;
            if item.is_empty() || !produced.insert(item) {
                return Err("生产记录无效");
            }
        }
        r.end()?;
        Ok(Self {
            inside,
            locker,
            produced,
        })
    }
}

/// 校验物品堆能否带离试验地块，仅允许真实物品离开。
pub fn transfer_out(s: &Stack) -> Result<(), &'static str> {
    match s.origin {
        Origin::Real => Ok(()),
        Origin::Virtual => Err("虚拟物品不能离开试验地块"),
    }
}
