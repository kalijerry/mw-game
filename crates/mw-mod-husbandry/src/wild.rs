//! 野生蜂巢：世界里长出来的蜂窝，右键收下一只蜂王和一只雄蜂，蜂巢随之消失。
//!
//! 这是蜂的唯一起点；之后靠蜂箱繁育。每个巢只能收一次，打掉拿走再放下也还是这一次。
//! 单机与服务端都用本模块做物品，保证两边给出的个体数据一致。
use crate::{DRONE_ITEM, QUEEN_ITEM};
use mw_genome::{Gene, Genome};
use mw_husbandry::bee_schema;
use mw_items::{ItemRegistry, ItemStack};

/// 野生蜂巢方块与里面的蜂种（基因表里的等位名）。
pub const WILD_HIVES: [(&str, &str); 5] = [
    ("base:wild_hive_field", "field"),
    ("base:wild_hive_shade", "shade"),
    ("base:wild_hive_frost", "frost"),
    ("base:wild_hive_marsh", "marsh"),
    ("base:wild_hive_deep", "deep"),
];

/// `block` 是野生蜂巢时给出里面的蜂种。
pub fn wild_hive_species(block: &str) -> Option<&'static str> {
    WILD_HIVES.iter().find(|h| h.0 == block).map(|h| h.1)
}

/// 蜂种 `species` 的纯种野蜂：其余位取中档，与蜂箱命令放入的亲本一致。
fn wild_genome(species: &str) -> Result<Genome, String> {
    let allele = bee_schema().allele(0, species).ok_or("未知蜂种")?;
    Ok(Genome {
        genes: [allele, 1, 1, 1, 1, 1].map(Gene::pure).to_vec(),
        identified: 0,
    })
}

/// 收一个野生蜂巢得到的两件个体物品：蜂王在前，雄蜂在后。
pub fn wild_bees(items: &ItemRegistry, species: &str) -> Result<[ItemStack; 2], String> {
    let genome = wild_genome(species)?;
    let make = |key: &str| {
        let id = items.id(key).ok_or_else(|| format!("物品表缺 {key}"))?;
        mw_individual::attach(items, ItemStack::new(id, 1), bee_schema(), &genome)
    };
    Ok([make(QUEEN_ITEM)?, make(DRONE_ITEM)?])
}
