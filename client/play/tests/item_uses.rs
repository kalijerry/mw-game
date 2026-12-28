//! 能做出来的东西都得有去处：有配方却没人用、戴不上、放不下的物品不许新增。
//!
//! 表里推得出的去处不用登记：当别的配方的料（含流体配方、厂房工序和废料处理），能吃、能穿、
//! 能当工具或燃料，能放成方块，是某条配方的工位。用途写在代码里、表里看不出来的，
//! 在 `item_uses/` 按主题登记一行 `物品 处理它的源文件`；登记的文件里要能找到接手它的代码。
//! 现在确实还没有去处的列在 `item_uses/known_gaps.txt`，补上用途后删掉那一行。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use mw_packs::quests::{default_layers, Layer, Task};
use mw_packs::Edition;
use mw_world::BlockRegistry;

/// 手里拿着 `key` 能不能摆成方块。
fn placeable(blocks: &dyn BlockRegistry, key: &str) -> bool {
    let key = key.strip_prefix("base:").unwrap_or(key);
    blocks.lookup(key).is_some()
        || blocks.lookup(&format!("base:{key}")).is_some()
        || mw_sandbox::mapping::RENAMED
            .iter()
            .any(|&(_, item, place)| place && item == key)
}

/// 三个版本里任一版本做得出、却从表里推不出去处的物品。
fn unexplained() -> BTreeSet<String> {
    let blocks = mw_play::default_blocks().unwrap();
    let book = mw_content::station_book().unwrap();
    let mut out = BTreeSet::new();
    for edition in Edition::ALL {
        let (items, recipes) = mw_play::edition_items(edition).unwrap();
        let key = |id| items.get(id).key.clone();
        let mut made = BTreeSet::new();
        let mut used = BTreeSet::new();
        for r in recipes.all() {
            made.insert(key(r.output.item));
            made.extend(recipes.extras(&r.id).iter().map(|s| key(s.item)));
            used.insert(r.station.clone());
            // 自己做自己（培养扩增之类）不算去处。
            let ins = r.ingredients();
            used.extend(
                ins.iter()
                    .filter(|s| s.item != r.output.item)
                    .map(|s| key(s.item)),
            );
        }
        // 流体配方和工序表里还有别名键（如 plate_copper），折算成物品表的正名。
        let real = |k: &str| items.id(k).map_or_else(|| k.to_owned(), key);
        for r in book.fluids() {
            made.extend(r.items_out.iter().map(|(k, _)| real(k)));
            used.insert(r.station.clone());
            let own = |k: &str| r.items_out.iter().any(|(o, _)| o == k);
            used.extend(
                r.items_in
                    .iter()
                    .filter(|(k, _)| !own(k))
                    .map(|(k, _)| real(k)),
            );
        }
        for step in mw_factory_host::plant_steps() {
            made.extend(step.outputs.iter().map(|(k, _)| real(k)));
            used.extend(step.inputs.iter().map(|(k, _)| real(k)));
            used.insert(step.block.to_string());
        }
        for k in made {
            let Some(id) = items.id(&k) else { continue };
            let d = items.get(id);
            let worn_or_eaten = d.food.is_some()
                || d.tool.is_some()
                || d.armor.is_some()
                || d.durability.is_some()
                || d.grid_tool
                || d.expand.is_some()
                || mw_mod_containers::fuel_burn_ms(&k).is_some();
            if !used.contains(&k) && !worn_or_eaten && !placeable(&blocks, &k) {
                out.insert(k);
            }
        }
    }
    out
}

/// `item_uses/` 下的登记：物品 → （登记文件名，第二列）。
fn registered() -> BTreeMap<String, (String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/item_uses");
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        for line in std::fs::read_to_string(&path).unwrap().lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (item, rest) = line.split_once(' ').unwrap_or((line, ""));
            let entry = (file.clone(), rest.trim().to_owned());
            assert!(
                out.insert(item.to_owned(), entry).is_none(),
                "{item} 登记了两次"
            );
        }
    }
    out
}

#[test]
fn everything_craftable_has_a_use() {
    let open = unexplained();
    let listed = registered();
    let missing: Vec<_> = open.iter().filter(|k| !listed.contains_key(*k)).collect();
    assert!(
        missing.is_empty(),
        "这些物品做得出却没有去处：{missing:?}\n先接上用途；用途在代码里的，到 client/play/tests/item_uses/ 按主题登记。"
    );
    let stale: Vec<_> = listed.keys().filter(|k| !open.contains(*k)).collect();
    assert!(stale.is_empty(), "这些登记已经用不着，删掉：{stale:?}");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (item, (file, source)) in &listed {
        if file != "known_gaps.txt" {
            assert!(
                repo.join(source).is_file(),
                "{file}：{item} 指向的 {source} 不存在"
            );
        }
    }
}

/// “放置”任务要的东西得真能摆成方块，否则这条任务永远完不成。
#[test]
fn placing_quests_name_placeable_things() {
    let blocks = mw_play::default_blocks().unwrap();
    let defaults = default_layers(|_| true).unwrap();
    let editions = Edition::ALL.iter().flat_map(|e| e.quest_layers());
    let layers = defaults
        .into_iter()
        .chain(editions.map(|text| Layer::from_json(text).unwrap()));
    let mut wrong = Vec::new();
    for quest in layers.flat_map(|layer| layer.quests) {
        for task in &quest.tasks {
            let Task::Place { block, .. } = task else {
                continue;
            };
            if !block.all().iter().any(|k| placeable(&blocks, k)) {
                wrong.push(format!("{}：{}", quest.id, block.all().join("/")));
            }
        }
    }
    assert!(wrong.is_empty(), "这些任务要放置放不下的东西：{wrong:#?}");
}
