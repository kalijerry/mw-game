//! 谐木原木内的四格苗床。相邻格沿方形边扩散，按下一次成熟或扩散的时刻分段。
use mw_magic::magic_essence_research_later::{zone_grows, CROP_MS, SAPLING_MS};
use mw_magic::Zone;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{parse, Site, Sites};
use mw_runtime::{BuildError, Builder, Module};
use std::num::NonZeroU64;

/// 谐木苗床存档域。
pub const GARDEN_ID: &str = "base:harmony_garden";
/// 用原木作育苗母株。
pub const GARDEN_BLOCK: &str = "base:harmony_wood_log";
/// 面板允许投放的种苗和养护品。
pub const INPUTS: [&str; 10] = [
    "harmony_wood_sapling",
    "crop_seed_rigid",
    "crop_seed_flow",
    "crop_seed_blaze",
    "crop_seed_decay",
    "harmony_fertilizer",
    "harmony_wood_planks",
    "cleansing_cloth",
    "repair_paste_infused",
    "organic_waste",
];
const OUTPUTS: [&str; 7] = [
    "harmony_wood_log",
    "quartz",
    "glass",
    "coal",
    "sulfur",
    "organic_waste",
    "repair_paste_infused",
];
const PERIOD: u64 = 60_000;
const DECAY: u8 = 5;
const LIMIT: u8 = 64;
/// 四格按顺时针编号，位图的低四位对应四格。剩余时间为零表示等待出货。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Garden {
    pub(crate) selected: u8,
    pub(crate) infected: u8,
    pub(crate) walls: u8,
    pub(crate) seeds: [u8; 4],
    pub(crate) left: [u64; 4],
    pub(crate) pulse: u64,
    pub(crate) out: [u8; 7],
}

impl Garden {
    /// 当前操作的苗床，从一开始。
    pub fn selected(&self) -> u8 {
        self.selected + 1
    }
    /// 四格依次给出种苗、剩余秒、染蚀和隔板状态。
    pub fn beds(&self) -> [(Option<&'static str>, u64, bool, bool); 4] {
        std::array::from_fn(|i| {
            let id = self.seeds[i];
            (
                (id != 0).then(|| INPUTS[usize::from(id - 1)]),
                self.left[i].div_ceil(1000),
                self.infected & (1 << i) != 0,
                self.walls & (1 << i) != 0,
            )
        })
    }
    fn spread(&self) -> u8 {
        let open = 15 & !self.walls;
        let from = self.infected & open;
        let near = (from << 1) | (from >> 3) | (from >> 1) | (from << 3);
        near & open & !self.infected
    }
    fn growing(&self, i: usize) -> bool {
        let mut zone = Zone::new(4, 0);
        zone.cur = 4 - u64::from(self.infected.count_ones());
        self.left[i] > 0
            && zone_grows(&zone)
            && (self.infected & (1 << i) == 0 || self.seeds[i] == DECAY)
    }
    fn next(&self) -> Option<u64> {
        let spread = (self.spread() != 0).then(|| PERIOD - self.pulse);
        (0..4)
            .filter(|&i| self.growing(i))
            .map(|i| self.left[i])
            .chain(spread)
            .min()
    }
    fn harvest(&mut self) {
        for i in 0..4 {
            if self.seeds[i] == 0 || self.left[i] != 0 {
                continue;
            }
            let k = usize::from(self.seeds[i] - 1);
            let (n, compost) = if k == 0 { (3, 1) } else { (1, 2) };
            if self.out[k] <= LIMIT - n && self.out[5] <= LIMIT - compost {
                self.out[k] += n;
                self.out[5] += compost;
                self.seeds[i] = 0;
            }
        }
    }
    fn put(&mut self, item: &str) -> Result<Vec<u8>, String> {
        if self.accepts(item) == 0 {
            return Err("这格暂时不能接收该物品".into());
        }
        let i = usize::from(self.selected);
        let bit = 1 << i;
        match item {
            "organic_waste" => self.infected &= !bit,
            "harmony_fertilizer" => {
                self.left[i] = self.left[i].saturating_sub(2 * PERIOD);
                self.harvest();
            }
            "harmony_wood_planks" => self.walls |= bit,
            "cleansing_cloth" => {
                self.infected &= !bit;
                self.out[6] += 1;
            }
            "repair_paste_infused" => {
                self.walls |= bit;
                self.infected &= !bit;
            }
            _ => {
                let id = INPUTS.iter().position(|&k| k == item).ok_or("不是种苗")? as u8 + 1;
                self.seeds[i] = id;
                self.left[i] = if id == 1 { SAPLING_MS } else { CROP_MS };
                if id == DECAY {
                    self.infected |= bit;
                }
            }
        }
        if self.spread() == 0 {
            self.pulse = 0;
        }
        Ok(vec![])
    }
}

impl Stocked for Garden {
    fn accepts(&self, item: &str) -> u64 {
        let i = usize::from(self.selected);
        let sick = self.infected & (1 << i) != 0;
        let open = self.walls & (1 << i) == 0;
        u64::from(match item {
            "organic_waste" => sick && !open,
            "harmony_fertilizer" => self.growing(i),
            "harmony_wood_planks" => open,
            "cleansing_cloth" => sick && self.out[6] < LIMIT,
            "repair_paste_infused" => sick && open,
            _ => INPUTS[..5].contains(&item) && !sick && self.seeds[i] == 0,
        })
    }
    fn stock(&self) -> Vec<(String, u64)> {
        OUTPUTS
            .iter()
            .zip(self.out)
            .filter(|(_, n)| *n != 0)
            .map(|(&k, n)| (k.into(), u64::from(n)))
            .collect()
    }
    fn held(&self) -> Vec<(String, u64)> {
        let mut held = self.stock();
        for (seed, _, _, _) in self.beds() {
            if let Some(k) = seed {
                held.push((k.into(), 1));
            }
        }
        held
    }
}
impl Site for Garden {
    const ID: &'static str = GARDEN_ID;
    type View = Self;
    fn place(args: &[&str]) -> Result<Self, String> {
        if !args.is_empty() {
            return Err("放置不带参数".into());
        }
        Ok(Self::default())
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("next", []) => {
                self.selected = (self.selected + 1) % 4;
                Ok(vec![])
            }
            ("store", [item, "1"]) => self.put(item),
            ("unload", [item, n]) => {
                let i = OUTPUTS.iter().position(|k| k == item).ok_or("未知产物")?;
                let n: u8 = parse(n)?;
                if n == 0 || n > self.out[i] {
                    return Err("余量不足".into());
                }
                self.out[i] -= n;
                self.harvest();
                Ok(vec![])
            }
            _ => Err("未知操作".into()),
        }
    }
    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        Ok(vec![])
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        self.next().and_then(NonZeroU64::new)
    }
    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let mut dt = to - from;
        let mut changed = false;
        while dt > 0 {
            let Some(next) = self.next() else { break };
            let step = next.min(dt);
            let spread = self.spread();
            for i in 0..4 {
                if self.growing(i) {
                    self.left[i] -= step;
                }
            }
            self.harvest();
            if spread != 0 {
                self.pulse += step;
                if self.pulse == PERIOD {
                    self.infected |= spread;
                    self.pulse = 0;
                }
            }
            changed = true;
            dt -= step;
        }
        changed
    }
    fn view(&self) -> Self {
        self.clone()
    }
    fn encode(&self) -> Vec<u8> {
        self.save()
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::load(bytes)
    }
}

/// 站点模块，供单机及联机权威宿主装配。
pub struct GardenModule;
impl Module for GardenModule {
    fn id(&self) -> &'static str {
        GARDEN_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [GARDEN_BLOCK.to_owned()])?;
        b.system(Sites::<Garden>::new(b.seed()))
    }
}
