//! 方块部分的字节：名单，再是沿 z 的连续段，一段 10 字节。载具格子坐标在
//! `mw_space_store::LIMIT` 以内，两字节装得下。
//!
//! `种类 u8（0 整船分段，1 变化）· 版本 u64 · [分段：有无起点 u8 · 起点 3×i16 · 到底没有 u8] ·
//! 名数 u32 · 名 · 段数 u32 · 每段 [起格 3×i16 · 长 u16 · 名号 u16]`
use crate::authority::vehicle_query::forms::{count, flag, option};
use mw_coord::Coord;
use mw_fleet::{BlockUpdate, VehicleBlocks, MOST_CHANGES, PAGE_CELLS, REPLY_RUNS};
use mw_save::{Reader, Writer};

/// 一辆一次最多多少种方块。
const MAX_NAMES: usize = 4096;
/// 一辆一次最多多少段。
const MAX_RUNS: usize = if MOST_CHANGES > REPLY_RUNS {
    MOST_CHANGES
} else {
    REPLY_RUNS
};

pub(super) fn put_cell(w: &mut Writer, at: [Coord; 3]) {
    for v in at {
        // 超出两字节的格子放不进空间，不会出现。
        w.u16(i16::try_from(v).unwrap_or(i16::MAX) as u16);
    }
}

pub(super) fn read_cell(r: &mut Reader<'_>) -> Result<[Coord; 3], String> {
    let mut at = [0; 3];
    for v in &mut at {
        *v = Coord::from(r.u16()? as i16);
    }
    Ok(at)
}

pub(super) fn put_update(w: &mut Writer, update: &BlockUpdate) {
    match update {
        BlockUpdate::Page {
            base,
            after,
            last,
            blocks,
        } => {
            w.u8(0).u64(*base);
            option(w, *after, put_cell);
            w.u8(u8::from(*last));
            put_blocks(w, blocks);
        }
        BlockUpdate::Changes { since, blocks } => {
            w.u8(1).u64(*since);
            put_blocks(w, blocks);
        }
    }
}

fn put_blocks(w: &mut Writer, b: &VehicleBlocks) {
    w.u32(b.names.len() as u32);
    for n in &b.names {
        w.str(n);
    }
    let mut runs: Vec<([Coord; 3], u16, u16)> = Vec::new();
    for &(at, name) in &b.cells {
        match runs.last_mut() {
            Some((from, len, i))
                if *i == name
                    && *len < u16::MAX
                    && at == [from[0], from[1], from[2] + Coord::from(*len)] =>
            {
                *len += 1;
            }
            _ => runs.push((at, 1, name)),
        }
    }
    w.u32(runs.len() as u32);
    for (from, len, name) in runs {
        put_cell(w, from);
        w.u16(len).u16(name);
    }
}

pub(super) fn read_update(r: &mut Reader<'_>) -> Result<BlockUpdate, String> {
    match r.u8()? {
        0 => {
            let base = r.u64()?;
            let after = if flag(r)? { Some(read_cell(r)?) } else { None };
            let last = flag(r)?;
            let blocks = read_blocks(r)?;
            Ok(BlockUpdate::Page {
                base,
                after,
                last,
                blocks,
            })
        }
        1 => {
            let since = r.u64()?;
            let blocks = read_blocks(r)?;
            Ok(BlockUpdate::Changes { since, blocks })
        }
        _ => Err("方块部分的种类不认识".into()),
    }
}

fn read_blocks(r: &mut Reader<'_>) -> Result<VehicleBlocks, String> {
    let mut b = VehicleBlocks::default();
    for _ in 0..count(r, MAX_NAMES)? {
        b.names.push(r.str()?.to_owned());
    }
    for _ in 0..count(r, MAX_RUNS)? {
        let [x, y, z] = read_cell(r)?;
        let (len, name) = (r.u16()?, r.u16()?);
        if usize::from(name) >= b.names.len() {
            return Err("方块序号超出名单".into());
        }
        if b.cells.len() + usize::from(len) > PAGE_CELLS {
            return Err("方块太多".into());
        }
        let cells = (0..len).map(|i| ([x, y, z + Coord::from(i)], name));
        b.cells.extend(cells);
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_fleet::{BlockLog, Have, Room, SpaceKey};
    use mw_space_store::Spaces;
    use mw_world::{BlockId, BlockPos, AIR};

    /// 船壳加甲板的样子：外面一层是钢，里面空着，共 `long`×10×20 的壳。
    fn ship(long: i64) -> Spaces {
        let mut cells = Vec::new();
        for x in 0..long {
            for y in 0..10 {
                for z in 0..20 {
                    if y == 0 || y == 9 || z == 0 || z == 19 || x == 0 || x == long - 1 {
                        cells.push((BlockPos::new(x, y, z), BlockId(1)));
                    }
                }
            }
        }
        let mut spaces = Spaces::new();
        spaces.restore(SpaceKey(0), &cells, Vec::new());
        spaces
    }

    fn sent(update: &BlockUpdate) -> usize {
        let mut w = Writer::new();
        put_update(&mut w, update);
        let bytes = w.finish();
        let mut r = Reader::new(&bytes);
        assert_eq!(&read_update(&mut r).unwrap(), update);
        assert!(r.is_empty());
        for cut in 0..bytes.len() {
            assert!(read_update(&mut Reader::new(&bytes[..cut])).is_err());
        }
        bytes.len()
    }

    fn name(id: BlockId) -> String {
        ["base:air", "base:steel_plate"][id.0 as usize].to_owned()
    }

    #[test]
    fn one_changed_cell_costs_the_same_on_any_ship() {
        let one = |long: i64| {
            let mut spaces = ship(long);
            let mut log = BlockLog::new(1);
            let at = BlockPos::new(1, 0, 1);
            spaces.get_mut(SpaceKey(0)).unwrap().set(at, AIR);
            log.record(2, [at]);
            let space = spaces.get(SpaceKey(0)).unwrap();
            let update = log.update(space, Have::At(1), &mut Room::default(), &name);
            sent(&update.unwrap())
        };
        let (small, big) = (one(10), one(1900));
        println!("改一格：{small} / {big} 字节");
        assert_eq!(small, big);
        assert!(big < 64, "{big}");
    }

    #[test]
    fn a_whole_big_ship_fits_in_pages() {
        let spaces = ship(1900);
        let space = spaces.get(SpaceKey(0)).unwrap();
        let mut log = BlockLog::new(1);
        let (mut have, mut pages, mut bytes, mut cells) = (Have::Nothing, 0, 0, 0);
        loop {
            let update = log.update(space, have, &mut Room::default(), &name);
            let update = update.unwrap();
            pages += 1;
            bytes += sent_once(&update);
            let BlockUpdate::Page {
                base, last, blocks, ..
            } = update
            else {
                panic!("整船应当分段");
            };
            cells += blocks.cells.len();
            if last {
                break;
            }
            have = Have::Partial {
                base,
                after: blocks.cells.last().unwrap().0,
            };
        }
        println!("{cells} 格：{pages} 段，{bytes} 字节");
        assert_eq!(cells, space.cells().len());
        assert!(cells > 90_000 && bytes < cells * 4, "{bytes}");
    }

    fn sent_once(update: &BlockUpdate) -> usize {
        let mut w = Writer::new();
        put_update(&mut w, update);
        w.finish().len()
    }
}
