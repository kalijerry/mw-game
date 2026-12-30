//! 生存模式里拿得到什么：从世界里的原料出发，把配方推到不动点。给各包的可达性测试用。

use std::collections::BTreeSet;

use mw_items::{ItemRegistry, RecipeRegistry};

/// 本土世界直接采掘或采集到的基础原料（不含库网、远外域与终局站点产物）。
pub const HOME_RAW: &str = "log cobble sand coal stone glass copper_ore iron_ore tin_ore zinc_ore \
                            nickel_ore quartz ore_sulfur clay grass ore_bauxite ore_fluorite ore_apatite limestone \
                            flower_red flower_blue bloom_gold bloom_white resin";

/// 库网稀有矿：需启用库网包并在本土地下开采（见 `network/src/authority/service/loader/rare.rs`）。
pub const VAULT_RAW: &str = "vault_ore_resonite vault_ore_resonite_charged";

/// 远外域矿石：须先造出远行舱并抵达 `base:far`（见 `mw-voyage::far_world`）。
pub const FAR_RAW: &str = "ore_tungsten";

/// 近外域和深外域矿石：须先坐对应舱级的远行舱抵达。
pub const OUTER_RAW: &str = "ore_silver ore_titanium ore_iridium ore_reef_crystal ore_reef_slag";

/// 终局站点产物：由微粒收集器产出，不走常规配方表。
pub const SITE_RAW: &str = "stellar_particle";

/// 只有厂房工序做得出、且不建厂就过不去的成品芯片。本包看不到厂房工序，可达性核对把它当
/// 外部供料；芯片链本身走得通由 `mw-factory-host` 的可达性测试核对。三、四代芯片不在此列：
/// 六、七档控制板另有不用芯片的配方，当外部供料反而会绕开钨和铂。
pub const PLANT_CHIPS: &str = "ic_g2";

/// 只有厂房工序做得出、机器壳又要用的非芯片部件，核对可达性时同样当外部供料；
/// 做法走得通由 `mw-factory-host` 的厂房测试核对。
pub const PLANT_PARTS: &str = "transformer_unit";

/// 时代大工程结给的工艺图纸。本包看不到合同，可达性核对把它们当外部供料；工程要的货不靠自己
/// 那张图纸做出来，由客户端的 `era_parts` 核对。
pub const ERA_PLANS: &str = "era_plan_electric era_plan_info era_plan_smart era_plan_beyond";

/// 时代入口设备的工位名。
const ERA_STATIONS: [&str; 2] = ["tungsten_reducer", "star_fuser_t7"];

/// 发电设备出的流体不在配方表里：`(要摆的方块, 要的流体, 出的流体)`。
/// 点着一代聚变环、接上等离子涡轮，热等离子进涡轮，冷却等离子从涡轮出口接走。
pub const PLASMA_STEP: (&[&str], &[&str], &[&str]) = (
    &[
        "fusion_ring_controller_t5",
        "fusion_ring_segment_t5",
        "fusion_magnet_t5",
        "plasma_turbine_controller_t5",
    ],
    &["fusion_feed_a", "fusion_feed_b"],
    &["hot_plasma", "cooled_plasma"],
);

/// 世界里直接挖得到、砍得到的全部原料；另有 `stellar_particle`，由微粒收集器产出、不走配方表。
/// 分阶段门禁测试请改用 [`HOME_RAW`] / [`VAULT_RAW`] / [`FAR_RAW`] / [`SITE_RAW`] 配合 [`reachable_from`]。
// heavy_sand 是世界里的沉积点和选矿副产物直接给的料。
pub const RAW: &str = "log cobble sand coal stone glass copper_ore iron_ore tin_ore zinc_ore \
                       nickel_ore quartz ore_sulfur ore_tungsten ore_silver ore_titanium ore_iridium \
                       clay grass ore_bauxite ore_fluorite ore_apatite limestone vault_ore_resonite vault_ore_resonite_charged \
                       flower_red flower_blue bloom_gold bloom_white resin stellar_particle heavy_sand";

/// 从 [`RAW`] 和水出发，连同流体配方能拿到的全部物品键。
/// 工业满桶由化工控制器灌装，随流体配方推导。创造存储盘与发射回收件不作为原料。
/// `allowed` 限定能用的工位（手工和工作台总是准许）。
///
/// `items` 里缺某样原料时报错。
pub fn reachable(
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    allowed: impl Fn(&str) -> bool,
) -> Result<BTreeSet<String>, String> {
    reachable_from(items, recipes, RAW.split_whitespace(), allowed)
}

/// 从指定初始原料集合 `raw` 和水出发，连同流体配方能拿到的全部物品键。
/// `allowed` 限定能用的工位（手工和工作台总是准许）；`items` 里缺某样原料时报错。
pub fn reachable_from<'a>(
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    raw: impl IntoIterator<Item = &'a str>,
    allowed: impl Fn(&str) -> bool,
) -> Result<BTreeSet<String>, String> {
    reachable_with_fluids(items, recipes, raw, allowed).map(|(have, _)| have)
}

/// 同 [`reachable_from`]，另外返回拿得到的流体键。
pub fn reachable_with_fluids<'a>(
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    raw: impl IntoIterator<Item = &'a str>,
    allowed: impl Fn(&str) -> bool,
) -> Result<(BTreeSet<String>, BTreeSet<String>), String> {
    let book = crate::station_book().map_err(|e| e.to_string())?;
    let mut have = BTreeSet::new();
    for k in raw {
        have.insert(items.id(k).ok_or_else(|| format!("没有原料 {k}"))?);
    }
    have.extend(ERA_PLANS.split_whitespace().filter_map(|k| items.id(k)));
    let mut fluids: BTreeSet<&str> = BTreeSet::from(["water"]);
    loop {
        let before = (have.len(), fluids.len());
        for r in book.fluids() {
            let has = |k: &str| items.id(k).is_some_and(|i| have.contains(&i));
            // 多方块控制器的工位名不带档位，任何一档造得出来就行；分馏塔的工位名和方块名不同，查工位表。
            let tiers = || (1..=7).map(|t| format!("{}_t{t}", r.station));
            // 时代入口设备是整件放下的大型设备，物品表里没装这类设备时当外部供料。
            let outside = ERA_STATIONS.contains(&r.station.as_str())
                && tiers().all(|k| items.id(&k).is_none());
            let station = outside
                || has(&r.station)
                || tiers().any(|k| has(&k))
                || book.worker(r).is_some_and(&has);
            if allowed(&r.station)
                && station
                && r.items_in.iter().all(|(k, _)| has(k))
                && r.fluids_in.iter().all(|(f, _)| fluids.contains(f.as_str()))
            {
                fluids.extend(r.fluids_out.iter().map(|(f, _)| f.as_str()));
                have.extend(r.items_out.iter().filter_map(|(k, _)| items.id(k)));
            }
        }
        for r in recipes.all() {
            let station_ok = matches!(r.station.as_str(), "hand" | "workbench")
                || (allowed(&r.station)
                    // 工位名不是物品时（如分段装配线），造得出任意一台能跑它的设备就行。
                    && std::iter::once(r.station.as_str())
                        .chain(book.workers_of(&r.station))
                        .any(|k| items.id(k).is_some_and(|s| have.contains(&s))));
            if station_ok && r.ingredients().iter().all(|s| have.contains(&s.item)) {
                have.insert(r.output.item);
                have.extend(recipes.extras(&r.id).iter().map(|s| s.item));
            }
        }
        let built = |k: &&str| items.id(k).is_some_and(|i| have.contains(&i));
        let (parts, feeds, plasma) = PLASMA_STEP;
        if allowed(parts[0]) && parts.iter().all(built) && feeds.iter().all(|f| fluids.contains(f))
        {
            fluids.extend(plasma);
        }
        if (have.len(), fluids.len()) == before {
            break;
        }
    }
    let have = have.into_iter().map(|i| items.get(i).key.clone()).collect();
    Ok((have, fluids.into_iter().map(str::to_owned).collect()))
}

fn sources(text: &str) -> impl Iterator<Item = (String, String)> {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| v.get("sources")?.as_object().cloned())
        .into_iter()
        .flatten()
        .filter_map(|(item, how)| Some((item, how.as_str()?.to_owned())))
}

/// 底座各主题 `sources` 段：`(物品, 从哪来)`，给物品来源查询用。
pub fn theme_sources() -> Vec<(String, String)> {
    mw_sandbox::THEMES
        .iter()
        .flat_map(|(_, text)| sources(text))
        .collect()
}

/// 指定底座主题声明了非配方来源的物品键。按主题标识选取，不依赖说明文字。
pub fn theme_source_keys(theme: &str) -> BTreeSet<String> {
    mw_sandbox::THEMES
        .iter()
        .filter(|(name, _)| *name == theme)
        .flat_map(|(_, text)| sources(text))
        .map(|(item, _)| item)
        .collect()
}
