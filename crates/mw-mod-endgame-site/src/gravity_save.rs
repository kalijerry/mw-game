//! 引力压机的存档：按方块位置记阶段、约束环、应变与没送出的货（域 `workshop_gravity_press`）。

use crate::gravity::GravitySite;
use mw_endgame::gravity::{Grade, Phase, Press, Ring};
use mw_machine::Factory;
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

const VERSION: u8 = 1;

fn write(w: &mut Writer, p: &Press, owed: &BTreeMap<u32, u32>) {
    let (kind, stage, ms) = match p.phase {
        Phase::Idle => (0, 0, 0),
        Phase::Pressing {
            grade,
            stage,
            at_ms,
        } => (grade.number(), stage, at_ms),
        Phase::Venting { left_ms } => (4, 0, left_ms),
        Phase::Halted => (5, 0, 0),
    };
    let (ring, life) = p.ring.map_or((0, 0), |r| (r.grade.number(), r.life));
    w.u8(p.grade.number()).u8(kind).u8(stage).u64(ms);
    w.u8(ring).u8(life).u64(p.strain_ms).u8(p.collapses);
    w.u64(p.made).u32(owed.len() as u32);
    for (&item, &n) in owed {
        w.u32(item).u32(n);
    }
}

fn read(r: &mut Reader) -> Result<(Press, BTreeMap<u32, u32>), String> {
    let cut = |_| "引力压机存档被截断".to_string();
    let grade = |n| Grade::from_number(n).ok_or("引力压机存档里的等级非法".to_string());
    let chosen = grade(r.u8().map_err(cut)?)?;
    let (kind, stage, ms) = (
        r.u8().map_err(cut)?,
        r.u8().map_err(cut)?,
        r.u64().map_err(cut)?,
    );
    let phase = match kind {
        0 => Phase::Idle,
        1..=3 => Phase::Pressing {
            grade: grade(kind)?,
            stage,
            at_ms: ms,
        },
        4 => Phase::Venting { left_ms: ms },
        5 => Phase::Halted,
        _ => return Err("引力压机存档里的阶段非法".into()),
    };
    let ring = match (r.u8().map_err(cut)?, r.u8().map_err(cut)?) {
        (0, _) => None,
        (n, life) => Some(Ring {
            grade: grade(n)?,
            life,
        }),
    };
    let press = Press {
        grade: chosen,
        phase,
        ring,
        strain_ms: r.u64().map_err(cut)?,
        collapses: r.u8().map_err(cut)?,
        made: r.u64().map_err(cut)?,
    };
    press.check()?;
    let mut owed = BTreeMap::new();
    for _ in 0..r.u32().map_err(cut)? {
        owed.insert(r.u32().map_err(cut)?, r.u32().map_err(cut)?);
    }
    Ok((press, owed))
}

impl GravitySite {
    /// 全部压机的存档字节，含还没被方块认领的。先推进到存档时刻。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let now = factory.plant.now_ms();
        let mut rows = self.presses.rows.write().unwrap_or_else(|e| e.into_inner());
        let mut all = self.pending.clone();
        for (&pos, row) in rows.iter_mut() {
            row.elapse(now, &self.presses.ids);
            all.insert(pos, (row.press, row.owed.clone()));
        }
        let mut w = Writer::new();
        w.u8(VERSION).u32(all.len() as u32);
        for (pos, (press, owed)) in &all {
            w.pos(*pos);
            write(&mut w, press, owed);
        }
        w.finish()
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let cut = |_| "引力压机存档被截断".to_string();
        let mut r = Reader::new(bytes);
        if r.u8().map_err(|_| "引力压机存档为空")? != VERSION {
            return Err("未知的引力压机存档版本".into());
        }
        let mut pending = BTreeMap::new();
        for _ in 0..r.u32().map_err(cut)? {
            let pos = r.pos().map_err(cut)?;
            if pending.insert(pos, read(&mut r)?).is_some() {
                return Err("引力压机存档里位置重复".into());
            }
        }
        if !r.is_empty() {
            return Err("引力压机存档尾部多余".into());
        }
        let mut rows = self.presses.rows.write().unwrap_or_else(|e| e.into_inner());
        for (pos, row) in rows.iter_mut() {
            if let Some((press, owed)) = pending.remove(pos) {
                (row.press, row.owed) = (press, owed);
            }
        }
        drop(rows);
        self.pending = pending;
        Ok(())
    }
}
