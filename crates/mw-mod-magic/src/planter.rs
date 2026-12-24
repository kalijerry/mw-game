//! 区域种植装置：在自己这一层的 9×9 里，往空着的耕地上补种。作物是真方块。
//!
//! 装置只管放种子方块：读两层格子，挑“下面是耕地、本格是空气”的格，写第一阶段作物方块。
//! 生长归农田宿主，它按 [`PlanterView::sown`] 给这些格子建地块。范围、速度和耗能设计未给，暂定。
//!
//! 站点命令：`store 种子 件数`、`power 0|1`、`world 编号 方块名…`、`done 编号 0|1`。

use crate::planter_view::PlanterView;
use mw_runtime::sites::world_link::{Outbox, WorldRequest, MAX_READ};
use mw_runtime::sites::{parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const PLANTER_ID: &str = "base:area_planter_site";
/// 能装的种子，与农田的露天作物一一对应（`mw-packs` 有测试核对）。
pub const PLANTER_SEEDS: [&str; 34] = [
    "seed_wheat",
    "seed_rye",
    "seed_rice",
    "seed_maize",
    "seed_carrot",
    "seed_cabbage",
    "seed_potato",
    "seed_bean",
    "seed_pumpkin",
    "seed_tomato",
    "seed_chili",
    "seed_melon",
    "seed_berry",
    "seed_fiber",
    "seed_coffee",
    "seed_tea",
    "seed_hops",
    "seed_grape",
    "seed_cane",
    "seed_flax",
    "seed_bamboo",
    "seed_cactus",
    "seed_glowcap",
    "seed_cocoa",
    "seed_peanut",
    "seed_cucumber",
    "seed_garlic",
    "seed_leek",
    "seed_beet",
    "seed_barley",
    "seed_cotton",
    "seed_sunseed",
    "seed_herb",
    "seed_shroom",
];
/// 作业半径：9×9。
const RADIUS: i32 = 4;
const SIDE: i32 = RADIUS * 2 + 1;
const CELLS: usize = (SIDE * SIDE) as usize;
pub(crate) const CAP: u32 = 64;
/// 两轮之间的游戏毫秒与每轮至多种几格。
const CYCLE_MS: u64 = 2000;
const PER_CYCLE: usize = 4;
/// `sown` 里表示这格没有本装置种下的作物。
const NONE: u8 = u8::MAX;

/// 一台区域种植装置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AreaPlanter {
    seed: u8,
    count: u32,
    powered: bool,
    sown: [u8; CELLS],
    /// 本轮读到的结果：作物层是不是空气、下面是不是耕地。
    air: [bool; CELLS],
    soil: [bool; CELLS],
    out: Outbox,
}

fn offset(i: usize, y: i32) -> [i32; 3] {
    let i = i as i32;
    [i % SIDE - RADIUS, y, i / SIDE - RADIUS]
}

fn index([x, _, z]: [i32; 3]) -> Option<usize> {
    let (x, z) = (x + RADIUS, z + RADIUS);
    ((0..SIDE).contains(&x) && (0..SIDE).contains(&z)).then(|| (z * SIDE + x) as usize)
}

/// 种子名对应的第一阶段作物方块。
fn crop_block(seed: &str) -> String {
    format!("base:crop_{}_s1", seed.trim_start_matches("seed_"))
}

impl AreaPlanter {
    fn new() -> Self {
        Self {
            seed: 0,
            count: 0,
            powered: false,
            sown: [NONE; CELLS],
            air: [false; CELLS],
            soil: [false; CELLS],
            out: Outbox::default(),
        }
    }

    fn seeds(&self) -> Option<(&'static str, u32)> {
        (self.count > 0).then(|| (PLANTER_SEEDS[usize::from(self.seed)], self.count))
    }

    fn look(&mut self) {
        if !self.out.pending().is_empty() {
            return;
        }
        self.air = [false; CELLS];
        self.soil = [false; CELLS];
        for y in [-1, 0] {
            let all: Vec<usize> = (0..CELLS).collect();
            for part in all.chunks(MAX_READ) {
                let _ = self.out.read(part.iter().map(|&i| offset(i, y)).collect());
            }
        }
    }

    fn read(&mut self, args: &[&str]) -> Result<(), String> {
        let (offsets, names) = self.out.take_read(args)?;
        for (at, name) in offsets.into_iter().zip(names) {
            let i = index(at).ok_or("读请求超出范围")?;
            if at[1] < 0 {
                self.soil[i] = name == "base:farmland";
            } else {
                self.air[i] = name == "base:air";
                // 收掉或被挖掉的格子不再算本装置的。
                if name != "?" && !name.starts_with("base:crop_") {
                    self.sown[i] = NONE;
                }
            }
        }
        if self.out.pending().is_empty() {
            self.plant();
        }
        Ok(())
    }

    fn plant(&mut self) {
        let Some((seed, count)) = self.seeds() else {
            return;
        };
        if !self.powered {
            return;
        }
        let block = crop_block(seed);
        let free: Vec<usize> = (0..CELLS)
            .filter(|&i| self.air[i] && self.soil[i])
            .take(PER_CYCLE.min(count as usize))
            .collect();
        for i in free {
            let _ = self.out.write(offset(i, 0), &block, Some("base:air"));
        }
    }

    fn done(&mut self, args: &[&str]) -> Result<(), String> {
        let (request, ok) = self.out.take_write(args)?;
        if let (true, WorldRequest::Write { offset, .. }) = (ok, request) {
            let i = index(offset).ok_or("写请求超出范围")?;
            self.count = self.count.checked_sub(1).ok_or("没有种子")?;
            self.sown[i] = self.seed;
        }
        Ok(())
    }

    fn store(&mut self, item: &str, n: &str) -> Result<(), String> {
        let n: u32 = parse(n)?;
        let at = PLANTER_SEEDS
            .iter()
            .position(|&s| s == item)
            .ok_or("这台装置不收这个")?;
        if self.count > 0 && usize::from(self.seed) != at {
            return Err("先把装着的种子用完".into());
        }
        if n == 0 || n > CAP - self.count {
            return Err("装不下这么多".into());
        }
        // 正在写的那一批用的是旧种子，等它答复完再换。
        if usize::from(self.seed) != at && !self.out.pending().is_empty() {
            return Err("装置正忙，稍后再放".into());
        }
        self.seed = at as u8;
        self.count += n;
        Ok(())
    }
}

impl Site for AreaPlanter {
    const ID: &'static str = PLANTER_ID;
    type View = PlanterView;

    fn place(args: &[&str]) -> Result<Self, String> {
        if !args.is_empty() {
            return Err("区域种植装置放置不带参数".into());
        }
        Ok(Self::new())
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("store", [item, n]) => self.store(item, n)?,
            ("power", [on @ ("0" | "1")]) => self.powered = *on == "1",
            ("world", _) => self.read(args)?,
            ("done", _) => self.done(args)?,
            _ => return Err("不认识的操作或参数".into()),
        }
        Ok(Vec::new())
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        let items = self
            .seeds()
            .map_or_else(String::new, |(s, n)| format!("{s}*{n}"));
        Ok(format!("items:{items}").into_bytes())
    }

    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        NonZeroU64::new(CYCLE_MS - now % CYCLE_MS)
    }

    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        if from / CYCLE_MS == to / CYCLE_MS || self.count == 0 {
            return false;
        }
        self.look();
        true
    }

    fn view(&self) -> PlanterView {
        PlanterView {
            seeds: self.seeds(),
            powered: self.powered,
            sown: (0..CELLS)
                .filter(|&i| self.sown[i] != NONE)
                .map(|i| (offset(i, 0), PLANTER_SEEDS[usize::from(self.sown[i])]))
                .collect(),
            requests: self.out.pending().to_vec(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = vec![1, self.seed, u8::from(self.powered)];
        out.extend(self.count.to_le_bytes());
        out.extend(self.sown);
        out.extend(self.air.map(u8::from));
        out.extend(self.soil.map(u8::from));
        self.out.encode_into(&mut out);
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "区域种植装置存档无效";
        let [1, seed, powered @ 0..=1, rest @ ..] = bytes else {
            return Err(BAD.into());
        };
        let (count, rest) = rest.split_first_chunk::<4>().ok_or(BAD)?;
        let (sown, rest) = rest.split_first_chunk::<CELLS>().ok_or(BAD)?;
        let (air, rest) = rest.split_first_chunk::<CELLS>().ok_or(BAD)?;
        let (soil, mut tail) = rest.split_first_chunk::<CELLS>().ok_or(BAD)?;
        let out = Outbox::decode_from(&mut tail)?;
        let count = u32::from_le_bytes(*count);
        let known = |s: u8| usize::from(s) < PLANTER_SEEDS.len();
        let bad_cell = sown.iter().any(|&s| s != NONE && !known(s));
        if !tail.is_empty() || !known(*seed) || count > CAP || bad_cell {
            return Err(BAD.into());
        }
        Ok(Self {
            seed: *seed,
            count,
            powered: *powered == 1,
            sown: *sown,
            air: air.map(|v| v == 1),
            soil: soil.map(|v| v == 1),
            out,
        })
    }
}
