//! 默认任务书核对：全部包都开时没有断链、成环和完不成的任务，仓库里的任务表是新的。

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use mw_items::{ItemRegistry, RecipeRegistry};
use mw_packs::quests::{default_layers, Book, Known, Layer};
use mw_play::{source_book, Edition};

/// 和生物、维度、上报计数有关的默认任务出现时，在这里登记键名。
const MOBS: &[&str] = &[
    "mob_wanderer",
    "mob_wanderer_ranged",
    "mob_shocker",
    "mob_blinker",
    "rift_sentinel",
    "sanctum_warden",
    "fauna_hare",
    "fauna_boar",
    "fauna_sika_deer",
    "fauna_snow_elk",
    "fauna_badger",
    "fauna_beaver",
    "fauna_pheasant",
    "fauna_turkey",
    "fauna_squirrel",
    "fauna_marmot",
    "fauna_brown_bear",
    "fauna_black_bear",
    "fauna_polar_bear",
    "fauna_panda",
    "fauna_emu",
    "fauna_ostrich",
    "fauna_peacock",
];
const DIMENSIONS: &[&str] = &[
    "base:near",
    "base:far",
    "base:deep",
    "base:reef",
    "base:cinder_rift",
    "base:void_sanctum",
];
mod quest_signals;
use quest_signals as signals;

struct Game {
    items: BTreeSet<String>,
    obtainable: BTreeSet<String>,
    /// 机器配方做得出的物品和流体，`made:` 和 `made_fluid:` 计数只认这些。
    machined: BTreeSet<String>,
    piped: BTreeSet<String>,
    /// 机器配方里的（产物，用料）搭配，`made:<产物>/<用料>` 只认这些。
    routes: BTreeSet<(String, String)>,
    handmade: BTreeSet<String>,
}

impl Game {
    fn load((items, recipes): (ItemRegistry, RecipeRegistry)) -> Self {
        let sources = source_book(&items, &recipes);
        let raw: BTreeSet<&str> = mw_content::survival::RAW.split_whitespace().collect();
        let made: BTreeSet<_> = recipes.all().iter().map(|r| r.output.item).collect();
        // 化工、铸造一类的产物只登记在流体配方里。
        let book = mw_content::station_book().expect("流体配方表");
        let poured: BTreeSet<&str> = (book.fluids().iter())
            .flat_map(|r| r.items_out.iter().map(|(k, _)| k.as_str()))
            .collect();
        let mut game = Game {
            items: BTreeSet::new(),
            obtainable: BTreeSet::new(),
            machined: poured.iter().map(|k| (*k).to_owned()).collect(),
            piped: (book.fluids().iter())
                .flat_map(|r| r.fluids_out.iter().map(|(k, _)| k.clone()))
                .collect(),
            routes: (book.fluids().iter())
                .flat_map(|r| {
                    let outs = r.items_out.iter().chain(&r.fluids_out);
                    let ins = r.items_in.iter().chain(&r.fluids_in);
                    outs.flat_map(move |o| ins.clone().map(|i| (o.0.clone(), i.0.clone())))
                })
                .collect(),
            handmade: (recipes.all().iter())
                .filter(|r| r.is_grid() || r.station == "hand")
                .map(|r| items.get(r.output.item).key.clone())
                .collect(),
        };
        // 在手上和熔炉里做的不算机器产出。
        game.machined.extend(
            (recipes.all().iter())
                .filter(|r| r.station != "hand" && r.station != "workbench")
                .map(|r| items.get(r.output.item).key.clone()),
        );
        for r in recipes.all() {
            if r.station == "hand" || r.station == "workbench" {
                continue;
            }
            let out = items.get(r.output.item).key.clone();
            for used in r.ingredients() {
                let used = items.get(used.item).key.clone();
                game.routes.insert((out.clone(), used));
            }
        }
        for id in items.ids() {
            let key = items.get(id).key.clone();
            if made.contains(&id)
                || poured.contains(key.as_str())
                || raw.contains(key.as_str())
                || !sources.of(&key).is_empty()
            {
                game.obtainable.insert(key.clone());
            }
            game.items.insert(key);
        }
        game
    }
}

impl Known for Game {
    fn item(&self, k: &str) -> bool {
        self.items.contains(k)
    }
    fn obtainable(&self, k: &str) -> bool {
        self.obtainable.contains(k)
    }
    fn handmade(&self, k: &str) -> bool {
        self.handmade.contains(k)
    }
    fn mob(&self, k: &str) -> bool {
        MOBS.contains(&k)
    }
    fn dimension(&self, k: &str) -> bool {
        DIMENSIONS.contains(&k)
    }
    fn signal(&self, k: &str) -> bool {
        let of = |prefix, set: &BTreeSet<String>| {
            k.strip_prefix(prefix).map(|v| match v.split_once('/') {
                Some((out, used)) => {
                    set.contains(out) && self.routes.contains(&(out.to_owned(), used.to_owned()))
                }
                None => set.contains(v),
            })
        };
        of("made:", &self.machined)
            .or_else(|| {
                let good = k.strip_prefix("rail:hauled/")?;
                Some(self.items.contains(good) || self.piped.contains(good))
            })
            .or_else(|| of("made_fluid:", &self.piped))
            .unwrap_or_else(|| signals::reported(k))
    }
}

#[test]
fn default_quests_are_completable_and_listed() {
    let layers = default_layers(|_| true).expect("章节文件读得出");
    let mut ids = BTreeSet::new();
    for layer in &layers {
        assert!(
            !layer.drop_defaults && layer.remove.is_empty(),
            "默认层只增不删"
        );
        for q in &layer.quests {
            assert!(ids.insert(q.id.clone()), "任务标识重复：{}", q.id);
        }
    }
    check(&layers, Edition::Full, "docs/design/quests");
}

/// 只在固定地图里有的计数不能混进普通世界的名单。
#[test]
fn map_only_signals_are_refused() {
    let layer = Layer::from_json(
        r#"{"chapters": [{"id": "base:x", "title": "x"}], "quests": [{"id": "base:a",
        "chapter": "base:x", "title": "a",
        "tasks": [{"type": "signal", "key": "expedition:order_done"}]}]}"#,
    )
    .expect("读得出");
    let (book, _) = Book::build([&layer]);
    let found = book.audit(&Game::load(mw_play::base_items().expect("底座物品表")));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(signals::map_only_stays_out());
}

/// 底座层里要靠工业玩法包的物品才做得完的章节；标识前缀。
const NEEDS_PACKS: &[&str] = &["base:armor_", "base:build_", "base:outer_"];

/// 不开任何玩法包时，其余底座任务自己就要做得完。
#[test]
fn base_quests_work_without_packs() {
    let layers = default_layers(|_| false).expect("章节文件读得出");
    let (book, mut problems) = Book::build(&layers);
    let found = book.audit(&Game::load(mw_play::base_items().expect("底座物品表")));
    let own = |id: &str| !NEEDS_PACKS.iter().any(|p| id.starts_with(p));
    problems.extend(found.into_iter().filter(|p| own(&p.id)));
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn light_edition_quests_are_completable_and_listed() {
    let mut layers = default_layers(|_| true).expect("章节文件读得出");
    let mut ids = BTreeSet::new();
    for text in Edition::Light.quest_layers() {
        let layer = Layer::from_json(text).expect("轻量版章节文件读得出");
        for q in &layer.quests {
            assert!(q.id.starts_with("light:"), "标识要以 light: 开头：{}", q.id);
            assert!(ids.insert(q.id.clone()), "任务标识重复：{}", q.id);
        }
        layers.push(layer);
    }
    check(&layers, Edition::Light, "docs/design/quests/light");
}

/// 叠成一本书，核对断链、成环和拿不到的物品，再核对或重写 `dir` 下的任务表。
fn check(layers: &[Layer], edition: Edition, dir: &str) {
    let (book, mut problems) = Book::build(layers);
    problems.extend(book.audit(&Game::load(
        mw_play::edition_items(edition).expect("物品表"),
    )));
    assert!(problems.is_empty(), "{problems:#?}");

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lang = std::fs::read_to_string(root.join("assets/packs/default/lang/zh_cn.txt"))
        .expect("中文语言表");
    let names: BTreeMap<&str, &str> = (lang.lines())
        .filter_map(|l| l.strip_prefix("item.")?.split_once(" = "))
        .collect();
    let name = |k: &str| names.get(k).copied().unwrap_or(k).to_owned();
    let dir = root.join(dir);
    let write = std::env::var_os("MW_WRITE_QUESTS").is_some();
    for (chapter, count) in book.chapters().iter().zip(book.counts()) {
        println!("{} {}：{} 个任务", count.group, count.id, count.quests);
        let file = dir.join(format!("{}.md", chapter.id.replace(':', "-")));
        let table = book.table(chapter, &name);
        if write {
            std::fs::create_dir_all(&dir).expect("建任务表目录");
            std::fs::write(&file, &table).expect("写任务表");
        }
        let saved = std::fs::read_to_string(&file).unwrap_or_default();
        assert_eq!(
            saved.replace("\r\n", "\n"),
            table,
            "任务表过期，带 MW_WRITE_QUESTS=1 重跑本测试"
        );
    }
}

/// 质量校验，两个版本一起算。`debt.txt` 里是已合入但还不达标的章节和任务，总表不计它们。
/// 同步主干时带 `MW_WRITE_QUEST_DEBT=1` 重跑：新来的记进去，改好的划掉。
#[test]
fn quests_meet_quality_or_are_in_debt() {
    let mut layers = default_layers(|_| true).expect("章节文件读得出");
    let mut bad: BTreeMap<String, String> = BTreeMap::new();
    let mut clashes: BTreeMap<String, String> = BTreeMap::new();
    for edition in [Edition::Full, Edition::Light] {
        if edition == Edition::Light {
            let texts = Edition::Light.quest_layers();
            layers.extend((texts.iter()).map(|t| Layer::from_json(t).expect("轻量版章节")));
        }
        let (book, _) = Book::build(&layers);
        let game = Game::load(mw_play::edition_items(edition).expect("物品表"));
        for (wide, single) in book.look_alikes() {
            println!("请看一眼是否重复：{wide} 和 {single}");
        }
        for p in book.quality().into_iter().chain(book.craft_misses(&game)) {
            bad.entry(p.id).or_insert(p.what);
        }
        clashes.extend(book.clashes().into_iter().map(|p| (p.id, p.what)));
    }

    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/quests/debt.txt");
    let text = std::fs::read_to_string(&path).expect("欠账名单");
    let listed = |l: &str| !l.trim().is_empty() && !l.starts_with('#');
    let debt: BTreeSet<&str> = text.lines().filter(|l| listed(l)).map(str::trim).collect();
    let unlisted = |list: &BTreeMap<String, String>| -> Vec<(String, String)> {
        (list.iter().filter(|(id, _)| !debt.contains(id.as_str())))
            .map(|(id, what)| (id.clone(), what.clone()))
            .collect()
    };
    let owed = |id: &str| bad.contains_key(id) || clashes.contains_key(id);
    let new = unlisted(&bad);
    let crossed = unlisted(&clashes);
    let paid: Vec<_> = (debt.iter()).filter(|id| !owed(id)).collect();
    if std::env::var_os("MW_WRITE_QUEST_DEBT").is_some() {
        let keep = (text.lines()).filter(|l| !listed(l) || owed(l.trim()));
        let mut lines: Vec<&str> = keep.collect();
        let fresh: BTreeSet<&str> = (new.iter().chain(&crossed))
            .map(|(id, _)| id.as_str())
            .collect();
        lines.extend(fresh);
        std::fs::write(&path, lines.join("\n") + "\n").expect("写欠账名单");
        println!("新记 {new:#?}\n跨章 {crossed:#?}\n划掉 {paid:?}");
        return;
    }
    assert!(new.is_empty(), "不合任务质量标准：{new:#?}");
    // 几条线各写各的，合到一起才会跨章撞车或漏划，不该挡住别人：只提示，由统筹定期清。
    if !crossed.is_empty() {
        println!("和别的章节撞车，请改或记进 debt.txt：{crossed:#?}");
    }
    if !paid.is_empty() {
        println!("已经达标或删掉了，可以从 debt.txt 划掉：{paid:?}");
    }
}

mod quest_controllers;
