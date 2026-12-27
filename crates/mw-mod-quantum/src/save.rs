//! 量子机的存档：每台的设置和在算的题、欠着的卡，以及成果的有效时间（域 `workshop_quantum`）。

use crate::site::QuantumSite;
use mw_machine::Factory;
use mw_quantum::{Distance, Runner, Task};
use mw_runtime::{Reader, Writer};
use mw_world::BlockPos;
use std::collections::BTreeMap;

const VERSION: u8 = 1;

fn cut<E>(_: E) -> String {
    "量子机存档被截断".into()
}

fn choose<T: Copy>(all: &[T], n: u8) -> Result<T, String> {
    let found = all.get(usize::from(n)).copied();
    found.ok_or_else(|| "量子机存档里的选项非法".into())
}

fn write_runner(w: &mut Writer, r: &Runner) {
    w.u8(r.task as u8).u8(r.distance as u8);
    w.u8(r.running.map_or(0, |t| t as u8 + 1));
    for n in [r.left, r.total, r.steady, r.calibrating, r.made] {
        w.u64(n);
    }
}

fn read_runner(r: &mut Reader) -> Result<Runner, String> {
    let task = choose(&Task::ALL, r.u8().map_err(cut)?)?;
    let distance = choose(&Distance::ALL, r.u8().map_err(cut)?)?;
    let running = match r.u8().map_err(cut)? {
        0 => None,
        n => Some(choose(&Task::ALL, n - 1)?),
    };
    let mut n = || r.u64().map_err(cut);
    Ok(Runner {
        task,
        distance,
        running,
        left: n()?,
        total: n()?,
        steady: n()?,
        calibrating: n()?,
        made: n()?,
    })
}

impl QuantumSite {
    /// 全部状态的存档字节，含还没被方块认领的。先推进到存档时刻。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        if let Some(ids) = &self.ids {
            shared.elapse(factory.plant.now_ms(), ids);
        }
        let mut all: BTreeMap<BlockPos, (Runner, u32)> = self.pending.clone();
        let rows = shared.rows.iter();
        all.extend(rows.map(|(&p, row)| (p, (row.runner, row.owed))));
        let mut w = Writer::new();
        w.u8(VERSION).u64(shared.last_s).u64(shared.route_until);
        w.u64(shared.schedule_until).u64(shared.points);
        w.u32(all.len() as u32);
        for (p, (runner, owed)) in &all {
            w.pos(*p);
            write_runner(&mut w, runner);
            w.u32(*owed);
        }
        w.finish()
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader::new(bytes);
        if r.u8().map_err(cut)? != VERSION {
            return Err("未知的量子机存档版本".into());
        }
        let mut head = [0; 4];
        for n in &mut head {
            *n = r.u64().map_err(cut)?;
        }
        let mut pending = BTreeMap::new();
        for _ in 0..r.u32().map_err(cut)? {
            let p = r.pos().map_err(cut)?;
            let row = (read_runner(&mut r)?, r.u32().map_err(cut)?);
            if pending.insert(p, row).is_some() {
                return Err("量子机存档里位置重复".into());
            }
        }
        if !r.is_empty() {
            return Err("量子机存档尾部多余".into());
        }
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let shared = &mut *shared;
        [
            shared.last_s,
            shared.route_until,
            shared.schedule_until,
            shared.points,
        ] = head;
        for (p, row) in &mut shared.rows {
            if let Some(kept) = pending.remove(p) {
                (row.runner, row.owed) = kept;
            }
        }
        self.pending = pending;
        Ok(())
    }
}
