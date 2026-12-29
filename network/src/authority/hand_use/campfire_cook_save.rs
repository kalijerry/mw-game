//! 可选存档域 `campfire_cook` 的读写与编解码（旧存档缺省视为空）。

use super::campfire::Campfires;
use super::campfire_cook::CookingFire;
use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_sandbox::campfire_cook::CampfireCook;
use mw_save::StateStore;
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeMap;

/// 篝火直烤挂位的可选存档域名。
pub(in crate::authority) const COOK_STATE: &str = "campfire_cook";

impl Campfires {
    /// 读取可选 `campfire_cook` 存档域；缺省视为空。
    pub(in crate::authority) fn open(store: &mut dyn StateStore) -> Result<Self> {
        let mut out = Self::default();
        if let Some(bytes) = store.read_state(COOK_STATE)? {
            out.load_cook(&bytes)
                .map_err(|e| anyhow!("{COOK_STATE} 存档域损坏：{e}"))?;
        }
        Ok(out)
    }

    /// 将当前直烤挂位写入可选 `campfire_cook` 存档域。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        let bytes = self.encode_cook();
        if bytes.is_empty() {
            store.remove_state(COOK_STATE)?;
        } else {
            store.write_state(COOK_STATE, &bytes)?;
        }
        Ok(())
    }

    pub(super) fn encode_cook(&self) -> Vec<u8> {
        if self.cooking.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        out.extend((self.cooking.len() as u32).to_le_bytes());
        for ((dim, pos), entry) in &self.cooking {
            let dim_b = dim.as_str().as_bytes();
            out.extend((dim_b.len() as u16).to_le_bytes());
            out.extend(dim_b);
            out.extend(pos.iter().flat_map(|c| c.to_le_bytes()));
            out.extend(entry.last_ms.to_le_bytes());
            entry.cook.encode_into(&mut out);
        }
        out
    }

    pub(super) fn load_cook(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        if bytes.is_empty() {
            return Ok(());
        }
        const WORD: usize = std::mem::size_of::<Coord>();
        let mut buf = bytes;
        if buf.len() < 4 {
            return Err("长度不足");
        }
        let (n_b, rest) = buf.split_at(4);
        buf = rest;
        let count = u32::from_le_bytes(n_b.try_into().map_err(|_| "长度不足")?);
        let mut map = BTreeMap::new();
        for _ in 0..count {
            if buf.len() < 2 {
                return Err("长度不足");
            }
            let (dl, rest) = buf.split_at(2);
            let dlen = u16::from_le_bytes(dl.try_into().map_err(|_| "长度不足")?) as usize;
            if rest.len() < dlen + 3 * WORD + 8 {
                return Err("长度不足");
            }
            let (db, tail) = rest.split_at(dlen);
            let dim_s = std::str::from_utf8(db).map_err(|_| "维度名无效")?;
            let dim = DimensionId::parse(dim_s).map_err(|_| "维度名无效")?;
            let (pos_b, tail) = tail.split_at(3 * WORD);
            let mut pos = [0 as Coord; 3];
            for (axis, at) in pos.iter_mut().zip(pos_b.chunks_exact(WORD)) {
                *axis = Coord::from_le_bytes(at.try_into().map_err(|_| "长度不足")?);
            }
            let (ms_b, tail) = tail.split_at(8);
            let last_ms = u64::from_le_bytes(ms_b.try_into().map_err(|_| "长度不足")?);
            buf = tail;
            let cook = CampfireCook::decode_from(&mut buf)?;
            if !cook.is_empty() {
                map.insert((dim, pos), CookingFire { cook, last_ms });
            }
        }
        if !buf.is_empty() {
            return Err("尾部有多余字节");
        }
        self.cooking = map;
        Ok(())
    }

    /// 供测试与诊断读取某处篝火当前挂烤数量。
    #[cfg(test)]
    pub(in crate::authority) fn cook_len(&self, dim: &DimensionId, pos: [Coord; 3]) -> usize {
        self.cooking
            .get(&(dim.clone(), pos))
            .map_or(0, |e| e.cook.len())
    }
}

/// 提交成功后才执行的篝火内存状态变更。
pub(in crate::authority) enum CampfireEffect {
    Extinguish {
        dim: DimensionId,
        pos: [Coord; 3],
    },
    PushCook {
        dim: DimensionId,
        pos: [Coord; 3],
        key: String,
        now_ms: u64,
    },
}

/// 在事务提交成功后落账篝火熄灭清色或追加挂烤食物。
pub(in crate::authority) fn apply_effect(
    st: &mut crate::authority::state::AuthorityState,
    effect: CampfireEffect,
) {
    match effect {
        CampfireEffect::Extinguish { dim, pos } => {
            st.tools
                .campfires
                .color
                .retain(|b| b.dim != dim || b.at != pos);
        }
        CampfireEffect::PushCook {
            dim,
            pos,
            key,
            now_ms,
        } => {
            let popped = {
                let entry = st
                    .tools
                    .campfires
                    .cooking
                    .entry((dim.clone(), pos))
                    .or_insert_with(|| CookingFire {
                        cook: CampfireCook::default(),
                        last_ms: now_ms,
                    });
                let dt = now_ms.saturating_sub(entry.last_ms);
                entry.last_ms = now_ms;
                let popped = entry.cook.advance(dt);
                let _ = entry.cook.push(&key);
                popped
            };
            if !popped.is_empty() {
                let _ = st.in_dim(&dim, |s| {
                    super::campfire_cook::spawn_popped(s, pos, &popped)
                });
            }
        }
    }
}
