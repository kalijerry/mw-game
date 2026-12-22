//! 状态域 `base:blast` v1 的编码。
//!
//! 布局（小端）：`u64 现时毫秒`、`u64 步数`、`u64 波序号`；`u32 引信条数`＋各条
//! `i32 x, y, z, u64 到期步`，按坐标严格升序；`u8 有无传播中的波`，有则依次为 `u32 步龄`、
//! `u32 页数`＋各页（区块坐标，再是格子、强度、时刻三段行程编码）、`u32 未加载区块数`＋坐标、
//! `u32 待处理格数`＋各格（`u32 页号 << 12 | 格下标`，由弱到强、同强度按入队先后）。
//! 折算后的阻力与相邻页由前面的内容推出，不存。炸到一半存档，读回后接着扩，结果不变。

use crate::cell::{Cell, CellKind};
use crate::page::{Page, ABSENT};
use crate::wave::{Wave, LEVELS};
use crate::{BlastState, Pos, STEP_MS};
use mw_runtime::{Reader, Writer};
use mw_world::CHUNK_VOLUME;

/// 状态域版本号。
pub const STATE_VERSION: u32 = 1;

fn put(w: &mut Writer, p: Pos) {
    w.i32(p[0]).i32(p[1]).i32(p[2]);
}

fn get(r: &mut Reader) -> Result<Pos, String> {
    Ok([r.i32()?, r.i32()?, r.i32()?])
}

fn put_runs(w: &mut Writer, values: impl Iterator<Item = u16>) {
    let mut runs: Vec<(u32, u16)> = Vec::new();
    for v in values {
        match runs.last_mut() {
            Some((n, last)) if *last == v => *n += 1,
            _ => runs.push((1, v)),
        }
    }
    w.u32(runs.len() as u32);
    for (n, v) in runs {
        w.u32((n << 16) | u32::from(v));
    }
}

fn get_runs(
    r: &mut Reader,
    mut f: impl FnMut(usize, u16) -> Result<(), String>,
) -> Result<(), String> {
    let mut at = 0;
    for _ in 0..r.u32()? {
        let run = r.u32()?;
        let end = at + (run >> 16) as usize;
        if end > CHUNK_VOLUME {
            return Err("冲击波的区块数据过长".into());
        }
        for i in at..end {
            f(i, run as u16)?;
        }
        at = end;
    }
    if at != CHUNK_VOLUME {
        return Err("冲击波的区块数据不足".into());
    }
    Ok(())
}

/// 编码为 v1 字节，同一状态编码结果相同。
pub fn encode_v1(s: &BlastState) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(s.now_ms).u64(s.steps).u64(s.waves);
    w.u32(s.lit.len() as u32);
    for (&p, &at) in &s.lit {
        put(&mut w, p);
        w.u64(at);
    }
    match s.wave.as_ref().filter(|wave| !wave.settled()) {
        Some(wave) => {
            w.u8(1);
            put_wave(&mut w, wave);
        }
        None => {
            w.u8(0);
        }
    }
    w.finish()
}

fn put_wave(w: &mut Writer, wave: &Wave) {
    w.u32(u32::from(wave.age)).u32(wave.pages.len() as u32);
    for page in &wave.pages {
        put(w, page.chunk);
        let cells = page.cells.iter();
        put_runs(
            w,
            cells.map(|c| u16::from(c.resist) | ((c.kind as u16) << 8)),
        );
        put_runs(w, page.best.iter().copied());
        put_runs(w, page.when.iter().copied());
    }
    let absent = wave.index.iter().filter(|(_, &id)| id == ABSENT);
    w.u32(absent.clone().count() as u32);
    absent.for_each(|(&c, _)| put(w, c));
    let live: Vec<u32> = wave.pending().collect();
    w.u32(live.len() as u32);
    for entry in live {
        w.u32(entry);
    }
}

fn get_wave(r: &mut Reader, id: u64) -> Result<Wave, String> {
    let mut wave = Wave::new(id);
    wave.age = u16::try_from(r.u32()?).map_err(|_| "冲击波步龄过大")?;
    for n in 0..r.u32()? {
        let chunk = get(r)?;
        let mut cells = Box::new([Cell::AIR; CHUNK_VOLUME]);
        get_runs(r, |i, v| {
            let kind = match v >> 8 {
                0 => CellKind::Open,
                1 => CellKind::Breakable,
                2 => CellKind::Charge,
                3 => CellKind::Hard,
                _ => return Err("未知的冲击波格子".into()),
            };
            cells[i] = Cell::new(v as u8, kind);
            Ok(())
        })?;
        let mut page = Page::new(chunk, cells);
        get_runs(r, |i, v| {
            page.best[i] = v;
            (usize::from(v) < LEVELS)
                .then_some(())
                .ok_or_else(|| "冲击波强度越界".into())
        })?;
        get_runs(r, |i, v| {
            page.when[i] = v;
            Ok(())
        })?;
        wave.pages.push(page);
        if wave.index.insert(chunk, n).is_some() {
            return Err("冲击波区块重复".into());
        }
    }
    for _ in 0..r.u32()? {
        if wave.index.insert(get(r)?, ABSENT).is_some() {
            return Err("冲击波区块重复".into());
        }
    }
    for _ in 0..r.u32()? {
        let entry = r.u32()?;
        let page = wave.pages.get((entry >> 12) as usize);
        let level = page.map(|p| usize::from(p.best[(entry & 4095) as usize]));
        let level = level.filter(|&v| v > 0).ok_or("冲击波待处理格无效")?;
        wave.queue[level].push(entry);
        wave.top = wave.top.max(level);
    }
    Ok(wave)
}

/// 从 v1 字节还原。顺序不严格、数值越界、多余字节都返回说明。
pub fn decode_v1(bytes: &[u8]) -> Result<BlastState, String> {
    let mut r = Reader::new(bytes);
    let mut s = BlastState {
        now_ms: r.u64()?,
        steps: r.u64()?,
        waves: r.u64()?,
        ..BlastState::default()
    };
    if s.steps > s.now_ms / STEP_MS {
        return Err("爆炸步数超过现时毫秒".into());
    }
    for _ in 0..r.u32()? {
        let (p, at) = (get(&mut r)?, r.u64()?);
        if s.lit.last_key_value().is_some_and(|(&q, _)| q >= p) {
            return Err("引信未严格升序".into());
        }
        s.lit.insert(p, at);
        s.due.insert((at, p));
    }
    if r.u8()? == 1 {
        s.wave = Some(get_wave(&mut r, s.waves)?);
    }
    if !r.is_empty() {
        return Err("爆炸存档存在多余字节".into());
    }
    Ok(s)
}
