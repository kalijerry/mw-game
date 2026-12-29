//! 货单：纯底座默认货单、可选玩法包扩展货单、流浪商人货单与可预测分层筛选。

use crate::pricing::splitmix64;
use crate::Profession;
use serde::Deserialize;
use std::collections::BTreeSet;

/// 纯底座内置货单（仅引用纯底座已登记物品，无 `farm`/`husbandry` 硬依赖）。
pub const OFFERS_JSON: &str = include_str!("../data/offers.json");
/// 可选玩法包（`farm`/`husbandry`）扩展货单；仅在物品登记表存在对应键时挂载。
pub const OPTIONAL_OFFERS_JSON: &str = include_str!("../data/offers_optional.json");
/// 流浪商人内置货单（仅引用纯底座已登记物品）。
pub const WANDERING_OFFERS_JSON: &str = include_str!("../data/offers_wandering.json");
/// 每个阶位里非锚点随机池最多挑出的条数（可预测锚点始终全额保留）。
pub const POOL_PICKS_PER_TIER: usize = 2;

const fn default_tier() -> u8 {
    1
}
const fn default_xp() -> u32 {
    2
}

/// 交易方向，以玩家为主语。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// 玩家把货卖给村民，得工分。
    Sell,
    /// 玩家花工分向村民买货。
    Buy,
}

/// 条目何时开放。时代从 0（石器）起数。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Gate {
    /// 玩家到了这个时代起开放。
    From(u8),
    /// 属于该时代的材料：玩家走到更晚的时代才能买，免得用工分跳过时代门槛。
    Material(u8),
}

impl Gate {
    /// 玩家当前时代为 `era` 时是否开放。
    pub const fn open(self, era: u8) -> bool {
        match self {
            Self::From(first) => era >= first,
            Self::Material(of) => era > of,
        }
    }
}

/// 一条交易。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    /// 货单内唯一的名字。
    pub id: String,
    /// 由哪个行当经手。
    pub profession: Profession,
    /// 方向。
    pub side: Side,
    /// 不带命名空间的物品名。
    pub item: String,
    /// 一手的件数。
    pub count: u32,
    /// 一手的基准工分价。
    pub price: u32,
    /// 每个补货窗口最多成交的手数。
    pub daily_limit: u32,
    /// 开放时代条件。
    pub gate: Gate,
    /// 解锁该条目的村民阶位（`1..=5`）。
    #[serde(default = "default_tier")]
    pub tier: u8,
    /// 单手成交给予村民的交易经验。
    #[serde(default = "default_xp")]
    pub xp: u32,
    /// 是否为可预测锚点货单（为真时达标必出，否则按村民标识从池中确定性抽取）。
    #[serde(default)]
    pub predictable: bool,
    /// 可选附属标签（如探险图目标 `map:temple` 或铭文类别 `scroll:tool`）。
    #[serde(default)]
    pub meta_tag: Option<String>,
}

/// 货单数据有误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogError {
    /// JSON 不合格式。
    Json(String),
    /// 名字重复。
    Duplicate(String),
    /// 件数、价格或限量为零。
    Zero(String),
    /// 阶位不在 `1..=5` 内。
    BadTier(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    offers: Vec<Offer>,
}

/// 校验过的货单。
#[derive(Clone, Debug)]
pub struct OfferBook {
    offers: Vec<Offer>,
}

impl OfferBook {
    /// 读入并校验货单。
    pub fn from_json(json: &str) -> Result<Self, CatalogError> {
        let file: File =
            serde_json::from_str(json).map_err(|e| CatalogError::Json(e.to_string()))?;
        Self::validate(file.offers)
    }

    /// 合并主货单与可选扩展货单（不过滤物品，供校验或任务信号核对使用）。
    pub fn with_optional(base_json: &str, opt_json: &str) -> Result<Self, CatalogError> {
        Self::with_present_items(base_json, opt_json, |_| true)
    }

    /// 按登记表存在性加载：主货单与可选扩展中仅保留 `has_item` 为真的条目。
    pub fn with_present_items(
        base_json: &str,
        opt_json: &str,
        has_item: impl Fn(&str) -> bool,
    ) -> Result<Self, CatalogError> {
        let base: File =
            serde_json::from_str(base_json).map_err(|e| CatalogError::Json(e.to_string()))?;
        let opt: File =
            serde_json::from_str(opt_json).map_err(|e| CatalogError::Json(e.to_string()))?;
        let merged: Vec<Offer> = base
            .offers
            .into_iter()
            .chain(opt.offers)
            .filter(|o| has_item(&o.item))
            .collect();
        Self::validate(merged)
    }

    fn validate(offers: Vec<Offer>) -> Result<Self, CatalogError> {
        let mut seen = BTreeSet::new();
        for offer in &offers {
            if !seen.insert(offer.id.as_str()) {
                return Err(CatalogError::Duplicate(offer.id.clone()));
            }
            if offer.count == 0 || offer.price == 0 || offer.daily_limit == 0 {
                return Err(CatalogError::Zero(offer.id.clone()));
            }
            if !(1..=5).contains(&offer.tier) {
                return Err(CatalogError::BadTier(offer.id.clone()));
            }
        }
        Ok(Self { offers })
    }

    /// 全部条目，按数据文件顺序。
    pub fn all(&self) -> &[Offer] {
        &self.offers
    }

    /// 按名字取条目。
    pub fn get(&self, id: &str) -> Option<&Offer> {
        self.offers.iter().find(|o| o.id == id)
    }

    /// 某行当在时代 `era` 开放的全部条目（不限阶位）。
    pub fn open_for(&self, profession: Profession, era: u8) -> impl Iterator<Item = &Offer> {
        self.offers
            .iter()
            .filter(move |o| o.profession == profession && o.gate.open(era))
    }

    /// 某行当在阶位 `tier`、时代 `era` 下展示的条目（可预测分层）：
    /// 所有 `predictable` 锚点必出；每个阶位的非锚点池按 `villager_seed` 确定性选出至多
    /// [`POOL_PICKS_PER_TIER`] 条。
    pub fn offers_for(
        &self,
        profession: Profession,
        tier: u8,
        era: u8,
        villager_seed: u64,
    ) -> Vec<&Offer> {
        let mut out = Vec::new();
        for t in 1..=tier.clamp(1, 5) {
            let mut pool = Vec::new();
            for o in self
                .offers
                .iter()
                .filter(|o| o.profession == profession && o.tier == t && o.gate.open(era))
            {
                if o.predictable {
                    out.push(o);
                } else {
                    let key = splitmix64(villager_seed ^ (t as u64).wrapping_mul(0x517c_c1b7))
                        ^ hash_str(&o.id);
                    pool.push((key, o));
                }
            }
            pool.sort_by_key(|(k, o)| (*k, o.id.as_str()));
            out.extend(pool.into_iter().take(POOL_PICKS_PER_TIER).map(|(_, o)| o));
        }
        out
    }

    /// 从流浪商人货单确定性选取收购基础物资与稀有出售品条目 ID。
    pub fn pick_wandering(&self, seed: u64, sell_picks: usize, buy_picks: usize) -> Vec<String> {
        let pick = |side: Side, count: usize, salt: u64| {
            let mut rows: Vec<(u64, &str)> = self
                .offers
                .iter()
                .filter(|o| o.side == side)
                .map(|o| (splitmix64(seed ^ salt ^ hash_str(&o.id)), o.id.as_str()))
                .collect();
            rows.sort_by_key(|(k, id)| (*k, *id));
            rows.into_iter().take(count).map(|(_, id)| id.to_owned())
        };
        let mut ids: Vec<String> = pick(Side::Sell, buy_picks, 0x1a2b_3c4d).collect();
        ids.extend(pick(Side::Buy, sell_picks, 0x5e6f_7081));
        ids
    }
}

fn hash_str(s: &str) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    splitmix64(h)
}
