//! 热线的存档：每台的设置、热料和欠货，以及在路上的批次（域 `workshop_hot_line`）。

use crate::shared::key;
use crate::site::DecaySite;
use mw_decay::{Batch, Cell, Flight, Kind, Nuclide, Run, Thickness};
use mw_machine::Factory;
use mw_runtime::{Reader, Writer};
use mw_world::BlockPos;
use std::collections::BTreeMap;

const VERSION: u8 = 1;
const KINDS: [Kind; 4] = [Kind::Target, Kind::Splitter, Kind::Latch, Kind::Fixer];

fn write_batch(w: &mut Writer, b: &Batch) {
    for n in b.live.into_iter().chain([b.long, b.shards]) {
        w.u64(n);
    }
}

fn cut<E>(_: E) -> String {
    "热线存档被截断".into()
}

fn read_batch(r: &mut Reader) -> Result<Batch, String> {
    let mut n = || r.u64().map_err(cut);
    Ok(Batch {
        live: [n()?, n()?, n()?],
        long: n()?,
        shards: n()?,
    })
}

fn write_cell(w: &mut Writer, c: &Cell) {
    w.u8(c.kind as u8).u8(c.run as u8).u8(c.pick as u8);
    w.u32(c.left).u8(c.target.map_or(0, |t| t as u8 + 1));
    for b in [&c.batch, &c.ready, &c.tray] {
        write_batch(w, b);
    }
    w.u64(c.island).u8(u8::from(c.inbound)).u64(c.made);
}

fn choose<T: Copy>(all: &[T], n: u8) -> Result<T, String> {
    let found = all.get(usize::from(n)).copied();
    found.ok_or_else(|| "热线存档里的选项非法".into())
}

fn read_cell(r: &mut Reader) -> Result<Cell, String> {
    let mut c = Cell::new(choose(&KINDS, r.u8().map_err(cut)?)?);
    c.run = choose(&Run::ALL, r.u8().map_err(cut)?)?;
    c.pick = choose(&Nuclide::ALL, r.u8().map_err(cut)?)?;
    c.left = r.u32().map_err(cut)?;
    c.target = match r.u8().map_err(cut)? {
        0 => None,
        n => Some(choose(&Thickness::ALL, n - 1)?),
    };
    c.batch = read_batch(r)?;
    c.ready = read_batch(r)?;
    c.tray = read_batch(r)?;
    c.island = r.u64().map_err(cut)?;
    c.inbound = r.u8().map_err(cut)? == 1;
    c.made = r.u64().map_err(cut)?;
    Ok(c)
}

impl DecaySite {
    /// 全部热线的存档字节，含还没被方块认领的。先推进到存档时刻。
    pub fn save(&self, factory: &Factory) -> Vec<u8> {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        if let Some(ids) = &self.ids {
            shared.elapse(factory.plant.now_ms(), ids);
        }
        let mut all: BTreeMap<BlockPos, (Cell, BTreeMap<u32, u32>)> = self.pending.clone();
        for (&p, row) in &shared.rows {
            if let Some(cell) = shared.line.cells.get(&key(p)) {
                all.insert(p, (cell.clone(), row.owed.clone()));
            }
        }
        let mut w = Writer::new();
        w.u8(VERSION).u64(shared.last_s).u32(all.len() as u32);
        for (p, (cell, owed)) in &all {
            w.pos(*p);
            write_cell(&mut w, cell);
            w.u32(owed.len() as u32);
            for (&item, &n) in owed {
                w.u32(item).u32(n);
            }
        }
        w.u32(shared.line.flights.len() as u32);
        for f in &shared.line.flights {
            let [x, y, z] = f.to;
            w.pos(BlockPos::new(x, y, z)).u32(f.left);
            write_batch(&mut w, &f.batch);
        }
        w.finish()
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader::new(bytes);
        if r.u8().map_err(cut)? != VERSION {
            return Err("未知的热线存档版本".into());
        }
        let last_s = r.u64().map_err(cut)?;
        let mut pending = BTreeMap::new();
        for _ in 0..r.u32().map_err(cut)? {
            let p = r.pos().map_err(cut)?;
            let cell = read_cell(&mut r)?;
            let mut owed = BTreeMap::new();
            for _ in 0..r.u32().map_err(cut)? {
                owed.insert(r.u32().map_err(cut)?, r.u32().map_err(cut)?);
            }
            if pending.insert(p, (cell, owed)).is_some() {
                return Err("热线存档里位置重复".into());
            }
        }
        let mut flights = Vec::new();
        for _ in 0..r.u32().map_err(cut)? {
            let to = key(r.pos().map_err(cut)?);
            flights.push(Flight {
                to,
                left: r.u32().map_err(cut)?,
                batch: read_batch(&mut r)?,
            });
        }
        if !r.is_empty() {
            return Err("热线存档尾部多余".into());
        }
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let shared = &mut *shared;
        (shared.last_s, shared.line.flights) = (last_s, flights);
        for (&p, row) in &mut shared.rows {
            if let Some((cell, owed)) = pending.remove(&p) {
                shared.line.cells.insert(key(p), cell);
                row.owed = owed;
            }
        }
        self.pending = pending;
        Ok(())
    }
}
