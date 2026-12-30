//! 注谐台上的物品：配方表、底座摆放与稳定度、成品出口。
//!
//! 第一件放上去的是主材；之后的副材按放入顺序占副底座 1、5、2、6、3、7、4、8，
//! 所以连着放两件相同的就成一对。稳定度按 `mw-magic::stability` 计算。配方是暂定值，待平衡。

use crate::{infusion_gear, infusion_industry};
use mw_magic::magic_alchemy_multiblock::{
    AlchemyMultiblock, AlchemyRecipe, FeedResult, MultiblockError, MultiblockStability,
};
use mw_magic::{stability, Essence, Infusion, Spectrum, MAX_SIDE};

/// 一条注谐配方。
pub struct InfusionRecipe {
    /// 产物（不带 `base:`），也是 `infuse` 命令的参数。
    pub id: &'static str,
    /// 一次出几件产物。
    pub count: u32,
    /// 主材。
    pub main: &'static str,
    /// 副材与件数。
    pub sides: &'static [(&'static str, usize)],
    /// 要求的稳定度。
    pub stability: i32,
    /// 谐质清单。
    pub need: &'static [(Essence, u32)],
}

impl InfusionRecipe {
    /// 主材与副材是否正好符合这条配方。摆放顺序另由稳定度核对。
    pub fn matches_materials(&self, items: &[String]) -> bool {
        if items.first().map(String::as_str) != Some(self.main) {
            return false;
        }
        let mut have: Vec<&str> = items.iter().skip(1).map(String::as_str).collect();
        let mut want: Vec<&str> = self
            .sides
            .iter()
            .flat_map(|&(item, n)| std::iter::repeat_n(item, n))
            .collect();
        have.sort_unstable();
        want.sort_unstable();
        have == want
    }
}

/// 全部注谐配方。
pub const INFUSION_RECIPES: &[InfusionRecipe] = &[
    InfusionRecipe {
        id: "resonance_crystal",
        count: 1,
        main: "quartz",
        sides: &[("glass", 2)],
        stability: 50,
        need: &[(Essence::Tough, 10), (Essence::Cast, 10)],
    },
    InfusionRecipe {
        id: "harmony_alloy_ingot",
        count: 1,
        main: "ingot_steel",
        sides: &[("resonance_crystal", 2), ("glass", 2)],
        stability: 60,
        need: &[(Essence::Tough, 12), (Essence::Cast, 12)],
    },
    InfusionRecipe {
        id: "charm_reach",
        count: 1,
        main: "resonance_crystal",
        sides: &[("rod_bronze", 2)],
        stability: 50,
        need: &[(Essence::Tough, 8), (Essence::Cast, 8)],
    },
    InfusionRecipe {
        id: "charm_nourish",
        count: 1,
        main: "resonance_crystal",
        sides: &[("herb_extract", 2)],
        stability: 50,
        need: &[(Essence::Tough, 8), (Essence::Flow, 8)],
    },
    InfusionRecipe {
        id: "charm_magnet",
        count: 1,
        main: "resonance_crystal",
        sides: &[("iron_ingot", 2)],
        stability: 50,
        need: &[(Essence::Tough, 8), (Essence::Flow, 8)],
    },
    infusion_industry::STEEL,
    infusion_industry::SILICON,
    infusion_industry::PLASTIC,
    infusion_industry::CEMENT,
    infusion_industry::STAINLESS,
    infusion_industry::CATALYST,
    infusion_gear::INFUSED_STEEL,
    infusion_gear::DECAY_STEEL,
    InfusionRecipe {
        id: "infusion_frame_t1",
        count: 2,
        main: "infusion_pattern",
        sides: &[("rod_bronze", 2)],
        stability: 50,
        need: &[(Essence::Cast, 20)],
    },
];

/// 台上最多放几件：主材加八个副底座。
const MAX_ITEMS: usize = 1 + MAX_SIDE;
/// 第 n 件副材占哪个底座（0 起）。
const SEATS: [usize; MAX_SIDE] = [0, 4, 1, 5, 2, 6, 3, 7];

/// 所有配方用到的物品，按出现顺序去重。
pub fn recipe_ingredients() -> Vec<&'static str> {
    let mut out: Vec<&str> = Vec::new();
    for r in INFUSION_RECIPES {
        for item in std::iter::once(r.main).chain(r.sides.iter().map(|s| s.0)) {
            if !out.contains(&item) {
                out.push(item);
            }
        }
    }
    out
}

/// 台上还能放几件这种物品。
pub(crate) fn room(items: &[String], item: &str) -> u64 {
    if recipe_ingredients().contains(&item) {
        (MAX_ITEMS - items.len()) as u64
    } else {
        0
    }
}

fn layout(items: &[String]) -> [Option<&str>; MAX_SIDE] {
    let mut side: [Option<&str>; MAX_SIDE] = [None; MAX_SIDE];
    for (item, seat) in items.iter().skip(1).zip(SEATS) {
        side[seat] = Some(item.as_str());
    }
    side
}

/// 这组物品按放入顺序摆开后的稳定度与不成对底座号。
pub fn stability_of(items: &[String], required: i32) -> mw_magic::Stability {
    stability(&layout(items), required)
}

/// 台面状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Bench {
    pub items: Vec<String>,
    out: std::collections::BTreeMap<String, u32>,
    /// 正在注谐的产物。
    product: Option<&'static str>,
}

fn product(id: &str) -> Option<&'static str> {
    INFUSION_RECIPES.iter().find(|r| r.id == id).map(|r| r.id)
}

fn unstable(st: &MultiblockStability) -> String {
    format!("稳定度差 {}，不成对的底座：{:?}", st.deficit, st.unpaired)
}

impl Bench {
    pub(crate) fn put(&mut self, item: &str, n: u32) -> Result<(), String> {
        if n == 0 || u64::from(n) > room(&self.items, item) {
            return Err("底座放不下，或没有配方用得上它".into());
        }
        self.items.extend((0..n).map(|_| item.to_owned()));
        Ok(())
    }

    pub(crate) fn clear(&mut self) {
        for item in std::mem::take(&mut self.items) {
            *self.out.entry(item).or_default() += 1;
        }
    }

    pub(crate) fn unload(&mut self, item: &str, n: u32) -> Result<(), String> {
        let have = self.out.get_mut(item).ok_or("没有这种物品")?;
        *have = have.checked_sub(n).ok_or("没有这么多")?;
        if *have == 0 {
            self.out.remove(item);
        }
        Ok(())
    }

    /// 核对台上物品与稳定度，扣下材料并交接注谐进度；不合要求时什么都不动。
    pub(crate) fn begin(&mut self, id: &str) -> Result<(Spectrum, Infusion), String> {
        let r = INFUSION_RECIPES
            .iter()
            .find(|r| r.id == id)
            .ok_or("未知配方")?;
        if !r.matches_materials(&self.items) {
            return Err("台上的物品与配方不符".into());
        }
        // 现役注谐台没有接入稳定器，谐质到齐后直接出货。
        let mut multiblock = AlchemyMultiblock::new(0);
        let recipe = AlchemyRecipe {
            id: r.id.to_owned(),
            main_item: r.main.to_owned(),
            side: layout(&self.items).map(|item| item.map(str::to_owned)),
            essence_need: Spectrum::new(r.need),
            required_stability: r.stability,
            process_ms: 0,
            output_item: r.id.to_owned(),
            output_count: r.count,
            byproduct: None,
        };
        let st = match multiblock.start(recipe) {
            Ok(st) => st,
            Err(MultiblockError::CriticalInstability(st)) => return Err(unstable(&st)),
            Err(_) => return Err("无法启动注谐".into()),
        };
        if !st.ok() {
            return Err(unstable(&st));
        }
        for item in &self.items {
            if multiblock.feed_item(item) == FeedResult::Rejected {
                return Err("台上的物品与配方不符".into());
            }
        }
        let run = multiblock
            .handoff_instant_infusion()
            .ok_or("无法开始供谐")?;
        self.items.clear();
        self.product = Some(r.id);
        Ok(run)
    }

    /// 到齐后把产物放进出口；手动 `start` 的注谐没有产物，返回 `false` 等 `collect`。
    pub(crate) fn finish(&mut self) -> bool {
        let Some(p) = self.product.take() else {
            return false;
        };
        let count = INFUSION_RECIPES
            .iter()
            .find(|r| r.id == p)
            .map_or(1, |r| r.count);
        *self.out.entry(p.to_owned()).or_default() += count;
        true
    }

    pub(crate) fn out(&self) -> Vec<(String, u32)> {
        self.out.iter().map(|(i, n)| (i.clone(), *n)).collect()
    }

    /// 一段文本：`主副材,…;物品=件数,…;产物`。
    pub(crate) fn encode_into(&self, bytes: &mut Vec<u8>) {
        let out: Vec<String> = self.out.iter().map(|(i, n)| format!("{i}={n}")).collect();
        let text = format!(
            "{};{};{}",
            self.items.join(","),
            out.join(","),
            self.product.unwrap_or("")
        );
        bytes.extend(text.as_bytes());
    }

    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "注谐台物品存档无效";
        let text = std::str::from_utf8(bytes).map_err(|_| BAD)?;
        let [items, out, made] = text.split(';').collect::<Vec<_>>()[..] else {
            return Err(BAD.into());
        };
        let mut bench = Bench::default();
        for item in items.split(',').filter(|s| !s.is_empty()) {
            bench.put(item, 1)?;
        }
        for pair in out.split(',').filter(|s| !s.is_empty()) {
            let (item, n) = pair.split_once('=').ok_or(BAD)?;
            let n = n.parse().map_err(|_| BAD)?;
            bench.out.insert(item.to_owned(), n);
        }
        if !made.is_empty() {
            bench.product = Some(product(made).ok_or(BAD)?);
        }
        Ok(bench)
    }
}
