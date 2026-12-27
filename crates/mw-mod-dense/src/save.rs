//! 压机和烧结炉的存档：设置、在做的坯和欠着的东西（域 `workshop_dense_works`）。

use crate::row::{PressSet, Work};
use crate::site::{DenseSite, Kept};
use mw_endgame::dense_works::{Aim, Pace, Press, Sinter, MATERIALS};
use mw_machine::Factory;
use mw_runtime::{Reader, Writer};
use mw_world::BlockPos;
use std::collections::BTreeMap;

const VERSION: u8 = 1;

fn cut<E>(_: E) -> String {
    "致密核设备存档被截断".into()
}

fn bad() -> String {
    "致密核设备存档里的选项非法".into()
}

fn choose<T: Copy>(all: &[T], n: u8) -> Result<T, String> {
    all.get(usize::from(n)).copied().ok_or_else(bad)
}

fn material(r: &mut Reader) -> Result<u8, String> {
    let n = r.u8().map_err(cut)?;
    (usize::from(n) < MATERIALS.len())
        .then_some(n)
        .ok_or_else(bad)
}

fn flag(r: &mut Reader) -> Result<bool, String> {
    choose(&[false, true], r.u8().map_err(cut)?)
}

fn write_work(w: &mut Writer, work: &Work) {
    match work {
        Work::Press { set, job } => {
            w.u8(0).u8(set.material).u8(set.ordinary.into());
            w.u8(set.pace as u8).u8(set.skip_relief.into());
            w.u8(job.is_some().into());
            if let Some(j) = job {
                w.u8(j.material).u8(j.pure.into()).u8(j.pace as u8);
                w.u8(j.relieve.into()).u8(j.stage).u8(j.step_code());
                w.u32(j.stress).u32(j.left);
            }
        }
        Work::Furnace { aim, last, job } => {
            w.u8(1).u8(*aim as u8).u8(last.map_or(0, |a| a as u8 + 1));
            w.u8(job.is_some().into());
            if let Some(j) = job {
                w.u8(j.material).u8(j.aim as u8);
                w.u32(j.realign).u32(j.baked).u32(j.repress);
            }
        }
    }
}

fn read_press(r: &mut Reader) -> Result<Press, String> {
    let (material, pure) = (material(r)?, flag(r)?);
    let pace = choose(&Pace::ALL, r.u8().map_err(cut)?)?;
    let mut job = Press::new(material, pure, pace, flag(r)?);
    job.stage = r.u8().map_err(cut)?;
    if job.stage >= pace.stages() || !job.set_step_code(r.u8().map_err(cut)?) {
        return Err(bad());
    }
    (job.stress, job.left) = (r.u32().map_err(cut)?, r.u32().map_err(cut)?);
    Ok(job)
}

fn read_work(r: &mut Reader) -> Result<Work, String> {
    match r.u8().map_err(cut)? {
        0 => {
            let set = PressSet {
                material: material(r)?,
                ordinary: flag(r)?,
                pace: choose(&Pace::ALL, r.u8().map_err(cut)?)?,
                skip_relief: flag(r)?,
            };
            let job = flag(r)?.then(|| read_press(r)).transpose()?;
            Ok(Work::Press { set, job })
        }
        1 => {
            let aim = choose(&Aim::ALL, r.u8().map_err(cut)?)?;
            let last = match r.u8().map_err(cut)? {
                0 => None,
                n => Some(choose(&Aim::ALL, n - 1)?),
            };
            let mut job = None;
            if flag(r)? {
                let (material, aim) = (material(r)?, choose(&Aim::ALL, r.u8().map_err(cut)?)?);
                let mut n = || r.u32().map_err(cut);
                job = Some(Sinter {
                    material,
                    aim,
                    realign: n()?,
                    baked: n()?.min(Sinter::FULL),
                    repress: n()?,
                });
            }
            Ok(Work::Furnace { aim, last, job })
        }
        _ => Err(bad()),
    }
}

impl DenseSite {
    /// 全部状态的存档字节，含还没被方块认领的。先推进到存档时刻。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        if let Some(ids) = &self.ids {
            shared.elapse(factory.plant.now_ms(), ids);
        }
        let mut all: BTreeMap<BlockPos, Kept> = self.pending.clone();
        all.extend(shared.rows.iter().map(|(&p, row)| (p, Kept::of(row))));
        let mut w = Writer::new();
        w.u8(VERSION).u64(shared.last_s).u32(all.len() as u32);
        for (p, kept) in &all {
            w.pos(*p).u64(kept.made);
            write_work(&mut w, &kept.work);
            w.u32(kept.owed.len() as u32);
            for (item, n) in &kept.owed {
                w.u32(*item).u32(*n);
            }
        }
        w.finish()
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader::new(bytes);
        if r.u8().map_err(cut)? != VERSION {
            return Err("未知的致密核设备存档版本".into());
        }
        let last_s = r.u64().map_err(cut)?;
        let mut pending = BTreeMap::new();
        for _ in 0..r.u32().map_err(cut)? {
            let p = r.pos().map_err(cut)?;
            let made = r.u64().map_err(cut)?;
            let work = read_work(&mut r)?;
            let mut owed = Vec::new();
            for _ in 0..r.u32().map_err(cut)? {
                owed.push((r.u32().map_err(cut)?, r.u32().map_err(cut)?));
            }
            if pending.insert(p, Kept { work, owed, made }).is_some() {
                return Err("致密核设备存档里位置重复".into());
            }
        }
        if !r.is_empty() {
            return Err("致密核设备存档尾部多余".into());
        }
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        shared.last_s = last_s;
        for (p, row) in &mut shared.rows {
            if let Some(kept) = pending.remove(p) {
                kept.restore(row);
            }
        }
        self.pending = pending;
        Ok(())
    }
}
