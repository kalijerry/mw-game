//! 谐工作台。队员共用两路库存，按所装的模具和控制件运转。
mod codec;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{parse, Site, Sites};
use mw_runtime::{BuildError, Builder, Module};
use std::num::NonZeroU64;
/// 存档域。
pub const ID: &str = "base:essence_lab";
/// 台面入口。
pub const BLOCK: &str = "base:essence_workbench";
/// 可换模具、每批原料、产物。两路谐质各扣一份。
pub const ROUTES: &[(&str, &str, &str)] = &[
    ("field_surveyor", "grass", "research_sample"),
    ("data_press", "research_sample", "research_log"),
    ("replicator", "research_sample", "sample_supplement"),
    ("essence_tower", "quartz", "resonance_crystal"),
    ("essence_mixer", "ingot_tin", "wire_tin"),
    ("relay_reader", "ingot_nickel", "wire_nickel"),
    (
        "essence_terminal_portable",
        "plate_aluminum",
        "foil_aluminum",
    ),
    ("constant_water_tank", "wafer_blank", "wafer_clean"),
    ("freq_vault_harmony", "ingot_bronze", "gear_bronze"),
    ("essence_extract_pattern", "plate_aluminum", "catalyst"),
    ("sample_supplement", "ingot_steel", "gear_steel"),
    ("node_core", "ingot_brass", "rod_brass"),
    ("replicate_template", "wire_tin", "essence_extract_pattern"),
    ("arm_action_card", "gear_steel", "node_cap"),
    ("relay_binder", "wire_nickel", "essence_tank_label"),
    ("harmony_scanner", "foil_aluminum", "research_sample"),
    ("feed_grate_filter", "catalyst", "herb_bundle"),
    ("essence_filter", "rod_brass", "resonance_crystal"),
    ("research_log", "gear_bronze", "arm_action_card"),
    ("harmony_guide", "plate_steel", "relay_binder"),
    ("node_cap", "ingot_aluminum", "gear_aluminum"),
    ("essence_tank_label", "gear_aluminum", "feed_grate_filter"),
    ("relay_port", "biomass", "herb_bundle"),
    ("research_sample", "plate_brass", "gear_brass"),
    ("essence_tower", "gear_brass", "herb_bundle"),
];
/// 每种控制件占一个插槽。前三种元件互斥。
pub const PARTS: &[&str] = &[
    "essence_cell_t1",
    "essence_cell_t2",
    "essence_cell_t3",
    "timed_arm",
    "essence_valve",
    "essence_comparator",
    "essence_hysteresis",
    "essence_demand_link",
    "feed_mode_switch",
    "beam_sink",
];
/// 粉料和瓶装谐质。
pub const FEED: [&str; 2] = ["harmony_dust", "essence_vial"];
/// 工序编号和插槽顺序随第一版存档固定。
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Lab {
    route: u8,
    parts: u16,
    level: [u8; 2],
    raw: u8,
    out: u8,
    tool: bool,
    eject: bool,
    closed: bool,
    tripped: bool,
    left: u64,
}
impl Lab {
    /// 选定的模具、原料和产物。
    pub fn recipe(&self) -> (&'static str, &'static str, &'static str) {
        ROUTES[self.route as usize]
    }
    /// 两路余量、待加工量和每路容量。
    pub fn levels(&self) -> [u8; 4] {
        [self.level[0], self.level[1], self.raw, self.capacity()]
    }
    /// 已装控制件。
    pub fn has(&self, k: &str) -> bool {
        PARTS
            .iter()
            .position(|s| *s == k)
            .is_some_and(|i| self.parts & (1 << i) != 0)
    }
    /// 模具、阀门和失衡保护。
    pub fn flags(&self) -> (bool, bool, bool) {
        (self.tool, self.closed, self.tripped)
    }
    fn capacity(&self) -> u8 {
        match self.parts & 7 {
            1 => 8,
            2 => 16,
            4 => 32,
            _ => 4,
        }
    }
    fn ready(&self) -> bool {
        self.tool
            && !self.closed
            && !self.tripped
            && self.raw > 0
            && self.level.iter().all(|n| *n > 0)
            && self.out < 64
    }
    fn update(&mut self) {
        let gap = self.level[0].abs_diff(self.level[1]);
        if gap > 2 {
            self.tripped = true
        }
        if gap == 0 || (gap <= 2 && !self.has("essence_hysteresis")) {
            self.tripped = false
        }
        if self.ready() && self.left == 0 {
            self.left = if self.has("timed_arm") { 2000 } else { 6000 }
        }
    }
    fn put(&mut self, k: &str) -> Result<(), String> {
        if self.accepts(k) == 0 {
            return Err("插槽不匹配或库存已满".into());
        }
        if let Some(i) = PARTS.iter().position(|&s| s == k) {
            self.parts |= 1 << i
        } else if let Some(i) = FEED.iter().position(|&s| s == k) {
            self.level[i] += 1
        } else if k == self.recipe().0 {
            self.tool = true
        } else {
            self.raw += 1
        }
        Ok(())
    }
}
impl Stocked for Lab {
    fn accepts(&self, k: &str) -> u64 {
        if self.eject {
            return 0;
        }
        let cap = self.capacity();
        u64::from(if let Some(i) = PARTS.iter().position(|&s| s == k) {
            !self.has(k) && (i >= 3 || self.parts & 7 == 0)
        } else if let Some(i) = FEED.iter().position(|&s| s == k) {
            let n = self.level[i];
            let other = self.level[1 - i];
            n < cap
                && (!self.has("essence_demand_link") || n < self.raw)
                && (!self.has("feed_mode_switch") || n <= other)
                && (!self.has("essence_comparator") || n < other + 2)
        } else if k == self.recipe().0 {
            !self.tool
        } else {
            k == self.recipe().1 && self.raw < cap
        })
    }
    fn stock(&self) -> Vec<(String, u64)> {
        if self.eject {
            vec![(self.recipe().0.into(), 1)]
        } else if self.out == 0 {
            vec![]
        } else {
            vec![(self.recipe().2.into(), self.out.into())]
        }
    }
    fn held(&self) -> Vec<(String, u64)> {
        let mut h = self.stock();
        let (tool, raw, _) = self.recipe();
        for (k, n) in [
            (tool, (self.tool && !self.eject) as u8),
            (raw, self.raw),
            (FEED[0], self.level[0]),
            (FEED[1], self.level[1]),
        ] {
            if n > 0 {
                h.push((k.into(), n.into()))
            }
        }
        h.extend(
            PARTS
                .iter()
                .filter(|s| self.has(s))
                .map(|s| ((*s).into(), 1)),
        );
        h
    }
}
impl Site for Lab {
    const ID: &'static str = ID;
    type View = Self;
    fn place(args: &[&str]) -> Result<Self, String> {
        if args.is_empty() {
            Ok(Self::default())
        } else {
            Err("放置不带参数".into())
        }
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("next" | "prev" | "skip", []) if !self.tool && self.raw == 0 && self.out == 0 => {
                let count = ROUTES.len();
                let step = match op {
                    "prev" => count - 1,
                    "skip" => 5,
                    _ => 1,
                };
                self.route = ((usize::from(self.route) + step) % count) as u8;
            }
            ("valve", []) if self.has("essence_valve") => self.closed = !self.closed,
            ("dump", []) if self.has("beam_sink") && self.level[0] != self.level[1] => {
                let i = usize::from(self.level[1] > self.level[0]);
                self.level[i] -= 1
            }
            ("eject", []) if self.tool && !self.eject && self.raw == 0 && self.out == 0 => {
                self.eject = true
            }
            ("unload", [k, "1"]) if self.eject && *k == self.recipe().0 => {
                self.tool = false;
                self.eject = false
            }
            ("store", [k, "1"]) => self.put(k)?,
            ("unload", [k, n]) if *k == self.recipe().2 => {
                let n: u8 = parse(n)?;
                if n == 0 || n > self.out {
                    return Err("余量不足".into());
                }
                self.out -= n
            }
            _ => return Err("当前不能执行该操作".into()),
        }
        self.update();
        Ok(vec![])
    }
    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        Ok(vec![])
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        if self.ready() {
            NonZeroU64::new(self.left)
        } else {
            None
        }
    }
    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let mut dt = to - from;
        while dt > 0 && self.ready() {
            let step = dt.min(self.left);
            dt -= step;
            self.left -= step;
            if self.left == 0 {
                self.raw -= 1;
                self.level[0] -= 1;
                self.level[1] -= 1;
                self.out += 1;
                self.update()
            }
        }
        dt != to - from
    }
    fn view(&self) -> Self {
        self.clone()
    }
    fn encode(&self) -> Vec<u8> {
        self.save()
    }
    fn decode(b: &[u8]) -> Result<Self, String> {
        Self::load(b)
    }
}
/// 单机和远端共用的站点。
pub struct LabModule;
impl Module for LabModule {
    fn id(&self) -> &'static str {
        ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [BLOCK.to_owned()])?;
        b.system(Sites::<Lab>::new(b.seed()))
    }
}
