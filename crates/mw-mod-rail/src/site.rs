//! 认得哪些方块，和一个世界里的铁路状态。

use std::collections::{BTreeMap, BTreeSet};

use mw_railway::{Equipment, Loco, Railway, Rules, StationIo, StationView, TrainMark, Wagon};
use mw_world::{BlockId, BlockPos, BlockRegistry};

/// 一座变电所每秒用多少电（暂定）。
pub const SUBSTATION_POWER: u64 = 400;

/// 本模块认的方块名，不带 `base:`：轨道四种、车站、装卸设备六种、变电所、道砟。
pub const KEYS: [&str; 13] = [
    "rail_track",
    "rail_signal",
    "rail_siding",
    "rail_catenary",
    "rail_station",
    "rail_chute",
    "rail_tippler",
    "rail_arm",
    "rail_cold_dock",
    "rail_box_crane",
    "rail_gantry",
    "rail_substation",
    "gravel",
];

/// 机车物品键，顺序同 [`Loco::ALL`]。
pub const LOCOS: [&str; 3] = ["rail_loco_steam", "rail_loco_diesel", "rail_loco_electric"];

/// 货车物品键，顺序同 [`Wagon::ALL`]。
pub const WAGONS: [&str; 5] = [
    "rail_wagon_bulk",
    "rail_wagon_tank",
    "rail_wagon_cold",
    "rail_wagon_container",
    "rail_wagon_long",
];

/// 一件物品该装哪种车。`food` 是它能不能吃。
pub fn wagon_for(key: &str, food: bool) -> Wagon {
    let has = |words: &[&str]| words.iter().any(|w| key.split('_').any(|part| part == *w));
    if food || has(&["meat", "fish"]) {
        Wagon::Cold
    } else if has(&[
        "plate", "rod", "ingot", "pipe", "beam", "track", "shaft", "slab",
    ]) {
        Wagon::Long
    } else if has(&[
        "ore",
        "raw",
        "crushed",
        "washed",
        "dust",
        "powder",
        "gravel",
        "sand",
        "coal",
        "coke",
        "slag",
        "ash",
        "stone",
        "cobble",
        "clay",
        "salt",
        "tailings",
        "concentrate",
    ]) {
        Wagon::Bulk
    } else {
        Wagon::Container
    }
}

/// 方块是什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Track {
        signal: bool,
        siding: bool,
        wired: bool,
    },
    Station,
    Equipment(Equipment),
    Substation,
}

/// 按区块归好的已登记位置，区块载入时只核对本区块的。
pub(crate) type Seen = BTreeMap<mw_world::ChunkPos, BTreeSet<[mw_runtime::Coord; 3]>>;

/// 一个世界里的全部铁路。
#[derive(Clone, Debug, Default)]
pub struct RailSite {
    pub(crate) parts: BTreeMap<BlockId, Part>,
    pub(crate) gravel: Option<BlockId>,
    pub(crate) rules: Rules,
    pub(crate) railway: Railway,
    pub(crate) seen: Seen,
}

/// 拆掉车站时跟着掉出来的货和车辆。
pub type Shed = (BlockPos, Vec<(mw_railway::Cargo, u64)>);

pub(crate) fn key(p: BlockPos) -> [mw_runtime::Coord; 3] {
    [p.x, p.y, p.z]
}

pub(crate) fn at(p: [mw_runtime::Coord; 3]) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

impl RailSite {
    /// 按方块表认出铁路的方块；没有的就认不出。`rules` 是物品和流体编号。
    pub fn new(blocks: &dyn BlockRegistry, rules: Rules) -> Self {
        let track = |signal, siding, wired| Part::Track {
            signal,
            siding,
            wired,
        };
        let mut kinds = vec![
            track(false, false, false),
            track(true, false, false),
            track(false, true, false),
            track(false, false, true),
            Part::Station,
        ];
        kinds.extend(Equipment::ALL.map(Part::Equipment));
        kinds.push(Part::Substation);
        let find = |name: &str| blocks.lookup(&format!("base:{name}"));
        let mut parts = BTreeMap::new();
        for (name, part) in KEYS.iter().zip(kinds) {
            if let Some(first) = find(name) {
                let n = blocks.state(first).map_or(1, |s| s.kind.variants());
                for turn in 0..n {
                    parts.insert(BlockId(first.0 + u32::from(turn)), part);
                }
            }
        }
        Self {
            parts,
            gravel: find("gravel"),
            rules,
            railway: Railway::new(rules),
            seen: Seen::new(),
        }
    }

    /// 按游戏时间推进。
    pub fn advance(&mut self, ms: u64, io: &mut dyn StationIo) {
        self.railway.advance(ms, io);
    }

    /// 车站页面的内容；不是车站为 `None`。
    pub fn view(&self, station: BlockPos) -> Option<StationView> {
        self.railway.view(key(station))
    }

    /// 设线路号，规则见 [`Railway::set_line`]。
    pub fn set_line(&mut self, station: BlockPos, line: u16) -> bool {
        self.railway.set_line(key(station), line)
    }

    /// 设发车间隔秒数。
    pub fn set_slot(&mut self, station: BlockPos, slot: u16) -> bool {
        self.railway.set_slot(key(station), slot)
    }

    /// 设这座车站是否装满才发车。
    pub fn set_wait_full(&mut self, station: BlockPos, on: bool) -> bool {
        self.railway.set_wait_full(key(station), on)
    }

    /// 设这条线是否优先。
    pub fn set_priority(&mut self, station: BlockPos, on: bool) -> bool {
        self.railway.set_priority(key(station), on)
    }

    /// 设这座车站收哪种车的货。
    pub fn set_takes(&mut self, station: BlockPos, takes: u8) -> bool {
        self.railway.set_takes(key(station), takes)
    }

    /// 设缺货量。
    pub fn set_need(&mut self, station: BlockPos, need: u16) -> bool {
        self.railway.set_need(key(station), need)
    }

    /// 全部车站。
    pub fn stations(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.railway.stations().map(at)
    }

    /// 全部变电所。
    pub fn substations(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.railway.substations().map(at)
    }

    /// 告诉某座变电所这一段有没有电。
    pub fn set_powered(&mut self, substation: BlockPos, on: bool) {
        self.railway.set_powered(key(substation), on);
    }

    /// 取走上次以来的交货记录。
    pub fn take_delivered(&mut self) -> mw_railway::Delivered {
        self.railway.take_delivered()
    }

    /// `center` 水平 `radius` 格以内的列车。
    pub fn marks(&self, center: [mw_runtime::Coord; 3], radius: i32) -> Vec<TrainMark> {
        self.railway.marks(center, radius)
    }

    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        self.railway.save()
    }

    /// 从字节读回，替换现有状态；读不出时保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let railway = Railway::load(self.rules, bytes).map_err(|e| e.to_string())?;
        self.seen.clear();
        let cells = railway.track().cells().map(|c| c.0);
        let fixtures = railway.stations().chain(railway.fixtures());
        for p in cells.chain(fixtures) {
            self.seen.entry(at(p).chunk()).or_default().insert(p);
        }
        self.railway = railway;
        Ok(())
    }

    /// `loco` 的物品编号。
    pub fn loco_item(&self, loco: Loco) -> u32 {
        let i = Loco::ALL.iter().position(|l| *l == loco).unwrap_or(0);
        self.rules.locos[i]
    }

    /// `wagon` 的物品编号。
    pub fn wagon_item(&self, wagon: Wagon) -> u32 {
        let i = Wagon::ALL.iter().position(|w| *w == wagon).unwrap_or(0);
        self.rules.wagons[i]
    }
}
