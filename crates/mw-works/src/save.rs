//! 存档：物品按名字存，方块表和物品表换了编号也读得回来。
//! 别的维度要什么（[`Works::set_asks`]）由宿主每次推进前重给，不存。

use std::collections::BTreeMap;

use mw_save::{Reader, Writer};
use mw_world::BlockPos;

use crate::desk::{Desk, Line};
use crate::order::{Kind, Order};
use crate::site::{Block, Placed};
use crate::{Item, Works};

const VERSION: u8 = 2;
/// 读档时一张清单最多几行，只为挡住坏数据。
const MAX_ROWS: u32 = 1 << 20;

impl Works {
    /// 存成字节；`name` 给出物品的登记键。
    pub fn save(&self, name: &dyn Fn(Item) -> Option<String>) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(VERSION).u64(self.carry_ms);
        w.u32(self.placed.len() as u32);
        for (&pos, p) in &self.placed {
            let block = Block::ALL.iter().position(|b| b.0 == p.block);
            w.pos(pos).u8(block.unwrap_or(0) as u8);
            w.u8(p.channel).u8(u8::from(p.powered));
        }
        w.u32(self.desks.len() as u32);
        for (&pos, desk) in &self.desks {
            w.pos(pos);
            write_desk(&mut w, desk, name);
        }
        w.u32(self.held.len() as u32);
        for (&pos, goods) in &self.held {
            w.pos(pos);
            write_goods(&mut w, goods, name);
        }
        w.finish()
    }

    /// 从字节读回；读不出时保持原样。认不出的物品连同它的单子一起丢掉。
    pub fn load(&mut self, bytes: &[u8], id: &dyn Fn(&str) -> Option<Item>) -> Result<(), String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != VERSION {
            return Err("统筹存档版本不认识".into());
        }
        let carry_ms = r.u64()?;
        let mut placed = BTreeMap::new();
        for _ in 0..rows(&mut r)? {
            let pos = r.pos()?;
            let block = Block::ALL.get(usize::from(r.u8()?)).ok_or("统筹方块不对")?;
            let (channel, powered) = (r.u8()?, r.u8()? != 0);
            let block = block.0;
            placed.insert(
                pos,
                Placed {
                    block,
                    channel,
                    powered,
                },
            );
        }
        let mut desks = BTreeMap::new();
        for _ in 0..rows(&mut r)? {
            let pos = r.pos()?;
            desks.insert(pos, read_desk(&mut r, id)?);
        }
        let mut held: BTreeMap<BlockPos, _> = BTreeMap::new();
        for _ in 0..rows(&mut r)? {
            let pos = r.pos()?;
            held.insert(pos, read_goods(&mut r, id)?);
        }
        if !r.is_empty() {
            return Err("统筹存档末尾有多余数据".into());
        }
        let desk = |p: &BlockPos| placed.get(p).is_some_and(|p| p.block == Block::Desk);
        if !desks.keys().all(desk) {
            return Err("统筹台和方块对不上".into());
        }
        (self.carry_ms, self.placed) = (carry_ms, placed);
        (self.desks, self.held) = (desks, held);
        Ok(())
    }
}

fn rows(r: &mut Reader<'_>) -> Result<u32, String> {
    let n = r.u32()?;
    (n <= MAX_ROWS)
        .then_some(n)
        .ok_or_else(|| "统筹存档行数不对".into())
}

fn write_goods(w: &mut Writer, goods: &BTreeMap<Item, u64>, name: &dyn Fn(Item) -> Option<String>) {
    w.u32(goods.len() as u32);
    for (&item, &n) in goods {
        w.str(&name(item).unwrap_or_default()).u64(n);
    }
}

fn read_goods(
    r: &mut Reader<'_>,
    id: &dyn Fn(&str) -> Option<Item>,
) -> Result<BTreeMap<Item, u64>, String> {
    let mut out = BTreeMap::new();
    for _ in 0..rows(r)? {
        let item = id(r.str()?);
        let n = r.u64()?;
        out.extend(item.map(|i| (i, n)));
    }
    Ok(out)
}

fn write_desk(w: &mut Writer, desk: &Desk, name: &dyn Fn(Item) -> Option<String>) {
    let key = |item| name(item).unwrap_or_default();
    w.u32(desk.orders.len() as u32);
    for o in &desk.orders {
        let kind = match o.kind {
            Kind::Own => 0,
            Kind::Remote => 1,
            Kind::Reserve => 2,
        };
        w.str(&key(o.item)).u64(o.qty).u64(o.made).u8(kind);
    }
    w.u8(desk.qty).u8(desk.page);
    w.u8(u8::from(desk.no_reserve)).u8(u8::from(desk.boosted));
    write_goods(w, &desk.reserves, name);
    write_goods(w, &desk.short, name);
    w.u32(desk.lines.len() as u32);
    for ((floor, item), l) in &desk.lines {
        w.pos(*floor).str(&key(*item));
        w.u64(l.left).u64(l.in_work).u64(l.quiet_ms).u64(l.ms);
        w.u8(u8::from(l.waiting));
        w.u8(u8::from(desk.slowest == Some((*floor, *item))));
    }
    w.u64(desk.since_ms).u32(desk.finished).u32(desk.boosts);
    w.u8(u8::from(desk.second.is_some()));
}

fn read_desk(r: &mut Reader<'_>, id: &dyn Fn(&str) -> Option<Item>) -> Result<Desk, String> {
    let mut desk = Desk::default();
    for _ in 0..rows(r)? {
        let item = id(r.str()?);
        let (qty, made) = (r.u64()?, r.u64()?);
        let kind = match r.u8()? {
            0 => Kind::Own,
            1 => Kind::Remote,
            2 => Kind::Reserve,
            _ => return Err("总单来源不对".into()),
        };
        desk.orders.extend(item.map(|item| Order {
            item,
            qty,
            made,
            kind,
        }));
    }
    (desk.qty, desk.page) = (r.u8()?, r.u8()?);
    (desk.no_reserve, desk.boosted) = (r.u8()? != 0, r.u8()? != 0);
    desk.reserves = read_goods(r, id)?;
    desk.short = read_goods(r, id)?;
    for _ in 0..rows(r)? {
        let floor = r.pos()?;
        let item = id(r.str()?);
        let line = Line {
            left: r.u64()?,
            in_work: r.u64()?,
            quiet_ms: r.u64()?,
            ms: r.u64()?,
            waiting: r.u8()? != 0,
        };
        let slowest = r.u8()? != 0;
        let Some(item) = item else {
            continue;
        };
        desk.lines.insert((floor, item), line);
        if slowest {
            desk.slowest = Some((floor, item));
        }
    }
    (desk.since_ms, desk.finished, desk.boosts) = (r.u64()?, r.u32()?, r.u32()?);
    if r.u8()? != 0 {
        desk.second = desk.orders.get(1).map(|o| o.item);
    }
    Ok(desk)
}
