//! 外域前哨：哪些方块是生保设备、摆在控制台周围怎样算进账里。
//!
//! 账怎么结算在 [`mw_life_support`]；这里只做方块名到设备的对应和建造条件。
//! 宿主扫控制台周围，把每块设备连同它脚下的方块名交给 [`Tally::add`]。

use mw_coord::Coord;
use mw_enclosure::{check, Limits, Shell, Verdict};
use mw_life_support::{Device, Fitting, CAPACITY};
use mw_world::{BlockAccess, BlockId, BlockPos};

pub use mw_enclosure::Interior;
pub use mw_life_support::{Outpost, Shortage, Status, Step};

/// 气密舱室的上限：内部格数和净高。
const ROOM: Limits = Limits {
    max_cells: 600,
    max_height: 8,
};

/// 前哨控制台；账记在它上面。
pub const CONSOLE: &str = "base:outpost_console";
/// 日照板：每块供 [`SOLAR_POWER`] 电。
pub const SOLAR: &str = "base:outpost_solar";
/// 一块日照板供的电。
pub const SOLAR_POWER: u64 = 32;
/// 设备方块和它对应的设备。
pub const DEVICES: [(&str, Device); 7] = [
    ("base:outpost_thermal", Device::Thermal),
    ("base:outpost_scrubber", Device::Scrubber),
    ("base:outpost_electrolyzer", Device::Electrolyzer),
    ("base:outpost_recycler", Device::Recycler),
    ("base:outpost_grow_bay", Device::GrowBay),
    ("base:outpost_brine_dryer", Device::BrineDryer),
    ("base:outpost_ice_melter", Device::IceMelter),
];
/// 设备离控制台的水平距离上限。
pub const REACH: i64 = 6;
/// 多少碳压成一块煤。
pub const CARBON_PER_COAL: u64 = 32;
/// 多少口粮装成一份干货（[`crop`]）。
pub const FOOD_PER_DRIED: u64 = 64;
/// 返程补给：一舱货到家后空舱飞回去，最多捎这么多块冰。
pub const ICE_PAYLOAD: u32 = 64;
/// 一块冰化成的净水，够一个人喝这么多秒。
pub const WATER_PER_ICE: u64 = 60;

/// 全部前哨方块名。
pub fn blocks() -> impl Iterator<Item = &'static str> {
    [CONSOLE, SOLAR]
        .into_iter()
        .chain(DEVICES.into_iter().map(|d| d.0))
}

/// 新开的前哨：出厂带一份氧和水，够把设备转起来。
pub fn fresh() -> Outpost {
    Outpost {
        oxygen: 600,
        water: 600,
        ..Outpost::default()
    }
}

/// 各外域每秒的温度偏移。
pub fn drift(dimension: &str) -> i64 {
    match dimension {
        "base:near" => -1,
        "base:far" => 2,
        "base:deep" => -3,
        _ => -2,
    }
}

/// 各地种植舱的口粮长成什么：近、深外域出浆果干，远外域和浮礁出菇干。
/// 两样都要，就得在两处各立一座前哨。
pub fn crop(dimension: &str) -> &'static str {
    match dimension {
        "base:far" | "base:reef" => "dried_mushroom",
        _ => "dried_berry",
    }
}

/// 扫到的设备。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    fitting: Fitting,
    solar: u64,
}

impl Tally {
    /// 记一块方块；`below` 是它脚下的方块名。不是前哨设备的忽略。
    /// 化冰机只有坐在风化层、真空尘或浮礁冻土上才出水。
    pub fn add(&mut self, name: &str, below: &str) {
        if name == SOLAR {
            self.solar += 1;
        }
        for (block, device) in DEVICES {
            let icy = device != Device::IceMelter || icy_ground(below);
            if name == block && icy {
                self.fitting = self.fitting.with(device, 1);
            }
        }
    }

    /// 这一站、这么多人时的结算条件。
    pub fn step(&self, dimension: &str, crew: u32) -> Step {
        Step {
            crew,
            power: self.solar * SOLAR_POWER,
            drift: drift(dimension),
            fitting: self.fitting,
        }
    }
}

/// 控制台上方那间气密舱室；没围合严实返回 `None`。`name` 把方块编号换成名字。
///
/// 空气和控制台以外的前哨设备算舱内，名字带 `door` 的算门，其余算墙（控制台可以嵌在地板里）。
pub fn room<'a>(
    world: &dyn BlockAccess,
    name: impl Fn(BlockId) -> &'a str,
    console: [Coord; 3],
) -> Option<Interior> {
    let classify = |id: BlockId| {
        let full = name(id);
        let n = full.strip_prefix("base:").unwrap_or(full);
        if id == mw_world::AIR || n == "air" || (full != CONSOLE && n.starts_with("outpost_")) {
            Shell::Open
        } else if n.contains("door") {
            Shell::Door
        } else {
            Shell::Wall
        }
    };
    let seed = BlockPos::new(console[0], console[1] + 1, console[2]);
    match check(world, classify, seed, ROOM) {
        Verdict::Formed(formed) => Some(formed.interior),
        _ => None,
    }
}

fn icy_ground(name: &str) -> bool {
    let name = name.strip_prefix("base:").unwrap_or(name);
    name.starts_with("regolith") || name == "vacuum_dust" || name == "reef_tundra_soil"
}

/// 把最多 `ice` 块冰分给各站，返回用掉几块。每块给当时水最少、又装得下的那站；
/// 一样少时给排在前面的。装不下的留在本土。
pub fn resupply(sites: &mut [&mut Outpost], ice: u32) -> u32 {
    let mut used = 0;
    while used < ice {
        let room = |s: &Outpost| s.water + WATER_PER_ICE <= CAPACITY;
        let Some(site) = sites.iter_mut().filter(|s| room(s)).min_by_key(|s| s.water) else {
            break;
        };
        site.water += WATER_PER_ICE;
        used += 1;
    }
    used
}

/// 从账里取走成品，返回 (煤, 干货) 件数；不够一件的留着。
pub fn harvest(site: &mut Outpost) -> (u32, u32) {
    let coal = site.carbon / CARBON_PER_COAL;
    let dried = site.food / FOOD_PER_DRIED;
    site.carbon -= coal * CARBON_PER_COAL;
    site.food -= dried * FOOD_PER_DRIED;
    (coal as u32, dried as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_life_support::Status;

    fn full(ground: &str) -> Tally {
        let mut tally = Tally::default();
        for _ in 0..4 {
            tally.add("base:outpost_solar", "base:stone");
        }
        for (block, _) in DEVICES {
            tally.add(block, ground);
        }
        tally
    }

    /// 四块日照板带全套设备，一人在每个外域都能住上两小时。
    #[test]
    fn four_panels_keep_one_person_alive_in_every_region() {
        for dim in ["base:near", "base:far", "base:deep", "base:reef"] {
            let mut site = fresh();
            let step = full("base:regolith_t1").step(dim, 1);
            assert_eq!(site.advance(7_200_000, &step), Status::Nominal, "{dim}");
            assert!(harvest(&mut site).1 > 0, "{dim}");
        }
    }

    #[test]
    fn ice_melter_needs_icy_ground() {
        assert_ne!(full("base:regolith_t2"), full("base:stone"));
        assert_eq!(full("base:vacuum_dust"), full("base:regolith_t1"));
    }

    /// 一个 3×2×3 的石头小间，控制台嵌在地板里。
    struct Hut {
        hole: bool,
    }

    impl BlockAccess for Hut {
        fn block(&self, p: BlockPos) -> Option<BlockId> {
            let inside =
                (-1..=1).contains(&p.x) && (-1..=1).contains(&p.z) && (1..=2).contains(&p.y);
            let open = inside || (self.hole && p == BlockPos::new(2, 1, 0));
            let around = self.hole && p.x > 2;
            Some(if open || around {
                mw_world::AIR
            } else {
                BlockId(1)
            })
        }
    }

    #[test]
    fn only_a_sealed_room_counts() {
        let room_of = |hole| room(&Hut { hole }, |_| "base:stone", [0, 0, 0]);
        let sealed = room_of(false).expect("围严了");
        assert!(sealed.contains(BlockPos::new(1, 2, 1)));
        assert!(!sealed.contains(BlockPos::new(2, 1, 0)));
        assert!(room_of(true).is_none());
    }

    #[test]
    fn the_regions_grow_two_different_crops() {
        assert_eq!(crop("base:near"), crop("base:deep"));
        assert_ne!(crop("base:near"), crop("base:far"));
        assert_eq!(crop("base:far"), crop("base:reef"));
    }

    #[test]
    fn supplies_go_to_the_driest_station_and_the_rest_stays_home() {
        let (mut wet, mut dry) = (fresh(), fresh());
        (wet.water, dry.water) = (CAPACITY - WATER_PER_ICE, 0);
        assert_eq!(resupply(&mut [&mut wet, &mut dry], 3), 3);
        assert_eq!((wet.water, dry.water), (CAPACITY - WATER_PER_ICE, 180));
        dry.water = CAPACITY - WATER_PER_ICE;
        assert_eq!(resupply(&mut [&mut wet, &mut dry], ICE_PAYLOAD), 2);
        assert_eq!((wet.water, dry.water), (CAPACITY, CAPACITY));
    }

    #[test]
    fn harvest_keeps_the_remainder() {
        let mut site = fresh();
        (site.carbon, site.food) = (70, 63);
        assert_eq!(harvest(&mut site), (2, 0));
        assert_eq!((site.carbon, site.food), (6, 63));
    }
}
