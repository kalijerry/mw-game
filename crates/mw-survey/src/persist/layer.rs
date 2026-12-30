//! 勘测图层二进制序列化以及勘测卷（版本 1/2）编解码实现。

use super::{ordered, read_pos, write_pos, SCROLL_VERSION_META, VERSION};
use crate::vein_meta::VeinMeta;
use crate::{Entry, Layer, Reading, SiteKey, SiteKind};
use mw_save::{Reader, Writer};

fn read_kind(v: u8) -> Result<SiteKind, String> {
    match v {
        0 => Ok(SiteKind::Deposit),
        1 => Ok(SiteKind::FluidField),
        2 => Ok(SiteKind::Ruin),
        _ => Err("未知场地类型".into()),
    }
}

impl Layer {
    pub(super) fn has_vein_meta(&self) -> bool {
        self.entries.values().any(|e| e.vein_meta.is_some())
    }

    pub(super) fn write_to(&self, w: &mut Writer) {
        w.u32(self.entries.len() as u32);
        for (k, e) in &self.entries {
            w.u8(k.kind as u8);
            write_pos(w, k.pos);
            w.u8(e.level).u8(e.reading.is_some() as u8);
            if let Some(r) = e.reading {
                w.u32(r.remaining).u64(r.at_ms);
            }
        }
    }

    pub(super) fn write_meta_to(&self, w: &mut Writer) {
        let items: Vec<_> = self
            .entries
            .iter()
            .filter_map(|(k, e)| e.vein_meta.map(|m| (k, m)))
            .collect();
        w.u32(items.len() as u32);
        for (k, m) in items {
            w.u8(k.kind as u8);
            write_pos(w, k.pos);
            m.write_to(w);
        }
    }

    pub(super) fn read_from(r: &mut Reader<'_>) -> Result<Self, String> {
        let mut layer = Self::default();
        let mut prev = None;
        for _ in 0..r.u32()? {
            let kind = read_kind(r.u8()?)?;
            let k = SiteKey {
                kind,
                pos: read_pos(r)?,
            };
            ordered(&mut prev, k)?;
            let level = r.u8()?;
            if level > 3 {
                return Err("勘测等级无效".into());
            }
            let reading = match r.u8()? {
                0 => None,
                1 if level == 3 => {
                    let remaining = r.u32()?;
                    if kind == SiteKind::FluidField && remaining > 1000 {
                        return Err("储量比例超出千分比范围".into());
                    }
                    Some(Reading {
                        remaining,
                        at_ms: r.u64()?,
                    })
                }
                _ => return Err("读数与勘测等级不匹配".into()),
            };
            layer.entries.insert(
                k,
                Entry {
                    level,
                    reading,
                    vein_meta: None,
                },
            );
        }
        Ok(layer)
    }

    pub(super) fn read_meta_from(&mut self, r: &mut Reader<'_>) -> Result<(), String> {
        let mut prev = None;
        for _ in 0..r.u32()? {
            let k = SiteKey {
                kind: read_kind(r.u8()?)?,
                pos: read_pos(r)?,
            };
            ordered(&mut prev, k)?;
            let meta = VeinMeta::read_from(r)?;
            let entry = self.entries.get_mut(&k).ok_or("矿脉元数据对应条目不存在")?;
            if entry.level == 0 {
                return Err("未发现条目不能携带矿脉元数据".into());
            }
            entry.vein_meta = Some(meta);
        }
        Ok(())
    }

    /// 制卷时间单独存放，不覆盖各场地的原始读数时刻。
    /// 含 `vein_meta` 时自动写版本 2；否则维持版本 1 以向后兼容旧读取器。
    pub fn to_scroll(&self, at_ms: u64) -> Vec<u8> {
        let mut w = Writer::new();
        let has_meta = self.has_vein_meta();
        w.u8(if has_meta {
            SCROLL_VERSION_META
        } else {
            VERSION
        })
        .u64(at_ms);
        self.write_to(&mut w);
        if has_meta {
            self.write_meta_to(&mut w);
        }
        w.finish()
    }

    /// 解码勘测卷（支持版本 1 与含矿脉元数据的版本 2）并合并到当前图层；校验失败时图层保持不变。
    pub fn read_scroll(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        let mut r = Reader::new(bytes);
        let ver = r.u8().map_err(|_| "勘测卷截断")?;
        if ver != VERSION && ver != SCROLL_VERSION_META {
            return Err("未知勘测卷版本");
        }
        let _at_ms = r.u64().map_err(|_| "缺少制卷时间")?;
        let mut layer = Self::read_from(&mut r).map_err(|_| "勘测卷条目无效")?;
        if ver == SCROLL_VERSION_META {
            layer
                .read_meta_from(&mut r)
                .map_err(|_| "勘测卷矿脉元数据无效")?;
        }
        if !r.is_empty() {
            return Err("勘测卷尾部有多余数据");
        }
        self.merge(&layer);
        Ok(())
    }
}
