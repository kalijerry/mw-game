//! 装配配方表之外的物品来源：全部取自游戏实际用的掉落、生成、种植和箱子数据。

mod dense;
mod drops;
mod garden;
mod given;
mod habitat;
mod infusion;
mod kitchen;
mod loot;
mod net_lab;
mod orbit;

pub use given::given_sources;
pub use infusion::infusion_needs;

use mw_items::source::{SourceBook, Way};
use mw_items::{ItemRegistry, ItemStack, RecipeRegistry};
use std::collections::BTreeSet;

/// 说明文字在语言表里的键前缀。
const NOTE: &str = "ui.source.";

fn note(suffix: &str) -> String {
    format!("{NOTE}{suffix}")
}

/// 全部来源。`items`、`recipes` 是本局装配好的表；表里没有的物品不登记。
pub fn source_book(items: &ItemRegistry, recipes: &RecipeRegistry) -> SourceBook {
    let mut b = Book {
        items,
        out: SourceBook::default(),
        home: Default::default(),
        outer: Default::default(),
    };
    // 先登记分布：有了它，后面笼统的“世界里开采或采集”就不再重复。
    habitat::add(&mut b);
    b.add(
        "vault_pedestal",
        Way::Interact,
        &[
            "vault_board_circuit",
            "vault_board_border",
            "vault_source",
            "vault_wire_straight",
            "vault_lamp",
        ],
        "vault_circuit",
    );
    dense::add(&mut b);
    drops::add(&mut b);
    loot::add(&mut b);
    kitchen::add(&mut b);
    plants(&mut b);
    orbit::add(&mut b);
    infusion::add(&mut b);
    garden::add(&mut b);
    net_lab::add(&mut b);
    themes(&mut b);
    for tier in 1..=7 {
        b.add(
            &format!("region_sample_t{tier}"),
            Way::Interact,
            &[&format!("core_drill_t{tier}")],
            "region_sample",
        );
    }
    b.add(
        "star_mark_crystal",
        Way::Plant,
        &["resolver_sample_port", "resolver_output_port"],
        "star_mark",
    );
    byproducts(&mut b, recipes);
    // 上面已经给出具体来历的，不再重复登记笼统的那条。
    for &(item, way, suffix) in given_sources() {
        if b.out.of(item).iter().all(|s| s.way == Way::Structure) {
            b.add(item, way, &[], suffix);
        }
    }
    b.add(
        "rocket_booster_used",
        Way::Plant,
        &[
            "launch_pad_t6",
            "launch_tower_t6",
            "launch_desk_t6",
            "crawler_dock_t6",
            "rocket_reusable",
            "propellant_can",
        ],
        "booster",
    );
    raw(&mut b);
    for id in items.ids() {
        let key = &items.get(id).key;
        if mw_mod_containers::fuel_burn_ms(key).is_some() {
            b.out.add_fuel(key, &note("fuel"));
        }
    }
    b.out
}

/// 把来源表填进配方站资料，界面从那里读。
pub fn with_sources(
    mut book: mw_items::StationBook,
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
) -> mw_items::StationBook {
    book.sources = source_book(items, recipes);
    book
}

/// 往来源表里登记，顺手丢掉本局没有的物品。
struct Book<'a> {
    items: &'a ItemRegistry,
    out: SourceBook,
    /// 已经写明主世界分布的物品。
    home: BTreeSet<String>,
    /// 已经写明外域分布的物品。
    outer: BTreeSet<String>,
}

impl Book<'_> {
    fn add(&mut self, item: &str, way: Way, needs: &[&str], suffix: &str) {
        if self.items.id(item).is_none() || needs.iter().any(|n| self.items.id(n).is_none()) {
            return;
        }
        let repeats = match suffix {
            "world" | "mine_ore" | "mine_plant" => self.home.contains(item),
            "outer" => self.outer.contains(item),
            _ => false,
        };
        // 遗迹箱子已经带几率登记过的，不再补一张空卡。
        let listed =
            suffix == "ruin_chest" && self.out.of(item).iter().any(|s| !s.chests.is_empty());
        if listed || (needs.is_empty() && repeats) {
            return;
        }
        self.out.add(item, way, needs, &note(suffix));
    }
}

/// 底座主题文件里写的来历。
fn themes(b: &mut Book<'_>) {
    for (item, how) in mw_content::survival::theme_sources() {
        let item = item.as_str();
        match how.as_str() {
            _ if item == "echo_shard" => {} // 由 given_sources 提供双语掉落说明。
            "世界里开采或采集" => b.add(item, Way::World, &[], "world"),
            "在远外域开采" => b.add(item, Way::World, &[], "outer"),
            "用空桶舀起" => b.add(item, Way::Interact, &["bucket"], "scoop"),
            "砂床浇铸" => b.add(item, Way::Interact, &[], "casting"),
            "主世界深层的深晶矿（需铁镐及以上开采）" => {
                b.add(item, Way::Mine, &[], "deep_crystal")
            }
            "主世界深层或炽裂隙的裂隙石（需深晶镐开采）" => {
                b.add(item, Way::Mine, &[], "rift_stone")
            }
            "在炽裂隙击败炽核守卫掉落" => b.add(item, Way::Mob, &[], "cinder_guardian"),
            "在终境圣所击败界核守卫获得" => {
                b.add(item, Way::Mob, &[], "sanctum_warden")
            }
            "轻量版：组装机合成终极核心" => {
                b.add(item, Way::Interact, &[], "omni_core")
            }
            "轻量版：工作台上任意五件终极核心合成" => {
                b.add(item, Way::Interact, &[], "omni_instrument")
            }
            "轻量版世界里合成" => b.add(item, Way::Interact, &[], "light_craft"),
            "空岛版在工作台合成" => b.add(item, Way::Interact, &[], "sky_craft"),
            h if h.ends_with("氧化而成") => b.add(item, Way::Interact, &[], "oxidize"),
            h if h.starts_with("收获") || h.ends_with("藤结果获得") => {
                b.add(item, Way::Farm, &[], "crop_harvest")
            }
            h if h.ends_with("树叶掉落") => b.add(item, Way::Mine, &[], "leaf_drop"),
            "清理草丛与高草时获得" => b.add(item, Way::Mine, &[], "grass_drop"),
            "击败夜间骸骨或探索遗迹获得" => b.add(item, Way::Mob, &[], "bone_drop"),
            "水下采集海带获得"
            | "洞穴与林地采集或骨粉扩散获得"
            | "菌丝地表采集获得"
            | "树干采集获得" => b.add(item, Way::World, &[], "world"),
            h if h.starts_with("铭刻台") => b.add(item, Way::Interact, &[], "inscribe"),
            h if h.starts_with("在炼药台") => b.add(item, Way::Interact, &[], "brewing"),
            "使用空桶从产奶家畜处获取" => {
                b.add(item, Way::Interact, &[], "brewing_milk")
            }
            "使用空桶从细雪方块舀取" => b.add(item, Way::Interact, &[], "brewing_snow"),
            "使用玻璃瓶从水源或盛水炼药锅装取" => {
                b.add(item, Way::Interact, &[], "brewing_water")
            }
            "将普通箭浸入盛有药水的炼药锅" => {
                b.add(item, Way::Interact, &[], "brewing_arrow")
            }
            h if h.starts_with("手持空白地图") => {
                b.add(item, Way::Interact, &["empty_map"], "filled_map")
            }
            // 剪刀采集和钓鱼在掉落表里登记过；作物类由种植表给出。
            // 合成方式还没定的件不算有来历。
            "地下遗迹宝箱" | "" | "世界里用剪刀采集" | "钓鱼" => {}
            "清理草丛与高草时获得" | "收获成熟小麦获得" | "击败夜间骸骨或探索遗迹获得" =>
                {}
            h if h.starts_with("收获") => b.add(item, Way::Farm, &[], "base_crop"),
            h if h.starts_with("清理") && h.contains("树叶") => {
                b.add(item, Way::World, &[], "base_sapling")
            }
            "采摘发光浆果垂藤获得"
            | "水下采集海带获得"
            | "洞穴与林地采集或骨粉扩散获得"
            | "菌丝地表采集获得"
            | "树干采集获得"
            | "甜瓜藤结果获得"
            | "南瓜藤结果获得" => b.add(item, Way::World, &[], "base_flora"),
            h if h.contains("合成方式另定") => {}
            other if other.starts_with("农田与饲养") => {}
            // 没收进语言表的说明原样显示。
            other => b.out.add(item, Way::Interact, &[], other),
        }
    }
}

/// 可达性测试认定的世界原料，上面都没登记的在这里补，两边不会对不上。
fn raw(b: &mut Book<'_>) {
    use mw_content::survival::{FAR_RAW, HOME_RAW, VAULT_RAW};
    for (list, suffix) in [
        (HOME_RAW, "world"),
        (VAULT_RAW, "world"),
        (FAR_RAW, "outer"),
    ] {
        for item in list.split_whitespace() {
            if b.out.of(item).iter().all(|s| s.way == Way::Structure) {
                b.add(item, Way::World, &[], suffix);
            }
        }
    }
}

/// 整座工厂的工序产物：投料加做这道工序的设备。
fn plants(b: &mut Book<'_>) {
    for step in mw_factory_host::plant_steps() {
        let mut needs: Vec<&str> = step
            .inputs
            .iter()
            .flat_map(|&(item, n)| (0..n).map(move |_| item))
            .collect();
        needs.push(step.block);
        for &(product, _) in step.outputs {
            b.add(product, Way::Plant, &needs, "plant");
        }
    }
}

/// 机器配方的第二产出不在配方表里，按主配方的投入登记。
fn byproducts(b: &mut Book<'_>, recipes: &RecipeRegistry) {
    use mw_content::shard_items::{
        comb_byproducts, era_byproducts, farm_byproducts, mix_byproducts, ore_byproducts,
        ore_grade_byproducts, ore_route_byproducts, recycle_byproducts,
    };
    let exists = |k: &str| b.items.id(k).is_some();
    let all = [
        ore_byproducts(),
        ore_grade_byproducts(),
        ore_route_byproducts(),
        farm_byproducts(&exists),
        era_byproducts(&exists),
        mix_byproducts(&exists),
        comb_byproducts(&exists),
        recycle_byproducts(&exists),
    ];
    for (from, key, _) in all.into_iter().flatten() {
        let Some(r) = recipes.get(&from) else {
            continue;
        };
        let needs: Vec<String> = r
            .ingredients()
            .iter()
            .map(|s: &ItemStack| b.items.get(s.item).key.clone())
            .collect();
        let needs: Vec<&str> = needs.iter().map(String::as_str).collect();
        b.add(&key, Way::Plant, &needs, "byproduct");
    }
    for r in recipes.all() {
        for out in recipes.extras(&r.id) {
            let needs: Vec<String> = r
                .ingredients()
                .iter()
                .map(|s: &ItemStack| b.items.get(s.item).key.clone())
                .collect();
            let needs: Vec<&str> = needs.iter().map(String::as_str).collect();
            let key = b.items.get(out.item).key.clone();
            b.add(&key, Way::Plant, &needs, "byproduct");
        }
    }
    for &(ore, cluster) in mw_mod_magic::ENRICH_ORES.iter() {
        b.add(cluster, Way::Plant, &[ore], "enrich");
    }
}
