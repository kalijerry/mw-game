//! 暂存差量：新建的堆加上对既有掉落物的绝对件数写入。

use crate::wire::{put_blob, Cur};
use mw_runtime::action::{ResKey, Stage};
use std::collections::BTreeMap;

const VERSION: u8 = 1;
const MAX_ITEMS: u32 = 4096;

/// 一堆待新建的掉落物。编号在提交时分配。
#[derive(Clone, Debug, PartialEq)]
pub struct NewDrop {
    /// 位置。
    pub pos: [f32; 3],
    /// 初速。
    pub vel: [f32; 3],
    /// 物品编号。
    pub item: u32,
    /// 物品键。
    pub key: ResKey,
    /// 件数。
    pub count: u32,
    /// 拾取冷却，毫秒。
    pub delay_ms: u32,
}

/// 掉落域的暂存差量，可编码。绝对写入：“编号 7 := 3 件”，不是“编号 7 减 2 件”。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropsStage {
    pub(crate) spawns: Vec<NewDrop>,
    pub(crate) counts: BTreeMap<u64, u32>,
}

impl DropsStage {
    /// 待新建的堆，按生成顺序。
    pub fn spawns(&self) -> &[NewDrop] {
        &self.spawns
    }

    /// 对既有掉落物的件数写入，按编号升序；0 表示移除。
    pub fn counts(&self) -> impl Iterator<Item = (&u64, &u32)> {
        self.counts.iter()
    }

    /// 暂存写入的件数。
    pub fn count_of(&self, id: u64) -> Option<u32> {
        self.counts.get(&id).copied()
    }
}

impl Stage for DropsStage {
    fn is_empty(&self) -> bool {
        self.spawns.is_empty() && self.counts.is_empty()
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend((self.counts.len() as u32).to_le_bytes());
        for (id, n) in &self.counts {
            out.extend(id.to_le_bytes());
            out.extend(n.to_le_bytes());
        }
        out.extend((self.spawns.len() as u32).to_le_bytes());
        for s in &self.spawns {
            s.pos
                .iter()
                .chain(&s.vel)
                .for_each(|v| out.extend(v.to_le_bytes()));
            out.extend(s.item.to_le_bytes());
            out.extend(s.count.to_le_bytes());
            out.extend(s.delay_ms.to_le_bytes());
            put_blob(&mut out, s.key.item.as_bytes());
            out.extend((s.key.data.len() as u32).to_le_bytes());
            for (k, v) in &s.key.data {
                put_blob(&mut out, k.as_bytes());
                put_blob(&mut out, v);
            }
        }
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut c = Cur(bytes);
        if c.take(1)?[0] != VERSION {
            return Err("不支持的暂存差量版本".into());
        }
        let mut stage = Self::default();
        for _ in 0..c.count(MAX_ITEMS, 12)? {
            let (id, n) = (c.u64()?, c.u32()?);
            if id == 0 || stage.counts.insert(id, n).is_some() {
                return Err(format!("掉落编号 {id} 非法或重复"));
            }
        }
        for _ in 0..c.count(MAX_ITEMS, 36)? {
            let pos = [c.f32()?, c.f32()?, c.f32()?];
            let vel = [c.f32()?, c.f32()?, c.f32()?];
            let (item, count, delay_ms) = (c.u32()?, c.u32()?, c.u32()?);
            if count == 0 || pos.iter().chain(&vel).any(|v| !v.is_finite()) {
                return Err("新建掉落物的件数或坐标非法".into());
            }
            let name = c.text()?;
            let mut data = Vec::new();
            for _ in 0..c.count(64, 8)? {
                data.push((c.text()?, c.blob()?.to_vec()));
            }
            if data.windows(2).any(|w| w[0].0 >= w[1].0) {
                return Err("附加数据未按键升序".into());
            }
            let key = ResKey::new(name, data);
            stage.spawns.push(NewDrop {
                pos,
                vel,
                item,
                key,
                count,
                delay_ms,
            });
        }
        if !c.0.is_empty() {
            return Err("暂存差量存在多余字节".into());
        }
        Ok(stage)
    }
}
