//! 地壳萃取塔的勘测成分、定向选择与进度。矿石与介质由机器域单独持有。

use super::{boosted, Cycle, Tower, WORK_PER_BLOCK};
use mw_oredist::extractor_cycle::MAX_CYCLE_BLOCKS;
use mw_runtime::{Reader, Writer};

impl Tower {
    pub(in crate::process_site) fn save(&self, writer: &mut Writer) {
        writer.u32(self.ordinary.components().len() as u32);
        for &(item, weight) in self.ordinary.components() {
            writer.u32(item).u32(weight);
        }
        writer
            .u32(self.ordinary.cursor())
            .u32(self.focused.cursor());
        match self.focus {
            None => writer.u8(0),
            Some(item) => writer.u8(1).u32(item),
        };
        writer.u64(self.work);
    }

    pub(in crate::process_site) fn load(reader: &mut Reader<'_>) -> Result<Self, String> {
        let count = reader.u32()? as usize;
        if count > MAX_CYCLE_BLOCKS {
            return Err("萃取塔矿石条目过多".into());
        }
        let mut parts = Vec::with_capacity(count);
        for _ in 0..count {
            let item = reader.u32()?;
            let weight = reader.u32()?;
            if parts.iter().any(|&(prev, _)| prev == item) {
                return Err("重复的萃取成分".into());
            }
            parts.push((item, weight));
        }
        let mut ordinary = Cycle::new(parts).ok_or("萃取塔成分权重无效")?;
        let ordinary_cursor = reader.u32()?;
        let focused_cursor = reader.u32()?;
        let focus = match reader.u8()? {
            0 => None,
            1 => Some(reader.u32()?),
            _ => return Err("萃取塔定向标志无效".into()),
        };
        if focus.is_some_and(|id| !ordinary.components().iter().any(|&(item, _)| item == id)) {
            return Err("萃取塔定向成分不存在".into());
        }
        let mut focused = boosted(&ordinary, focus)?;
        if !ordinary.restore_cursor(ordinary_cursor) || !focused.restore_cursor(focused_cursor) {
            return Err("萃取塔出矿轮次偏移无效".into());
        }
        let work = reader.u64()?;
        if work > WORK_PER_BLOCK {
            return Err("萃取塔在制进度无效".into());
        }
        Ok(Self {
            ordinary,
            focused,
            focus,
            work,
            grant: None,
        })
    }
}
