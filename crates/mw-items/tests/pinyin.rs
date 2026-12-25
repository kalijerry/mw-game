//! 拼音匹配共享函数、多音字词组、排名优先级与查询语法集成测试。

use mw_items::lookup::{search, search_with_names};
use mw_items::pinyin::{match_name, match_name_or_key, name_matches, syllables, NameMatch};
use mw_items::search::{
    filter_and_sort, CatalogSort, CraftabilityCache, CraftableFilter, ItemSearchMeta, SearchQuery,
};
use mw_items::{Inventory, ItemRegistry, RecipeRegistry};

#[test]
fn full_initials_partial_case_and_space_matching() {
    assert_eq!(
        match_name("工作台", "gongzuotai"),
        Some(NameMatch::PinyinFull)
    );
    assert_eq!(match_name("工作台", "gongzuo"), Some(NameMatch::PinyinFull));
    assert_eq!(match_name("工作台", "gongz"), Some(NameMatch::PinyinFull));
    assert_eq!(
        match_name("工作台", "gong zuo"),
        Some(NameMatch::PinyinFull)
    );
    assert_eq!(match_name("工作台", "zuotai"), Some(NameMatch::PinyinFull));
    assert_eq!(match_name("工作台", "gzt"), Some(NameMatch::PinyinInitials));
    assert_eq!(match_name("工作台", "GZT"), Some(NameMatch::PinyinInitials));
    assert_eq!(match_name("工作台", "gz"), Some(NameMatch::PinyinInitials));
    assert_eq!(match_name("工作台", "GongZuo"), Some(NameMatch::PinyinFull));
    assert_eq!(match_name("工作台", "工作台"), Some(NameMatch::Exact));
    assert_eq!(match_name("工作台", "工作"), Some(NameMatch::Literal));
    assert_eq!(match_name("工作台", ""), Some(NameMatch::Exact));
}

#[test]
fn syllable_boundary_and_v_umlaut_handling() {
    // `an` 不得误中“钢板”（gangban 内部），但应命中“暗影石”。
    assert!(!name_matches("钢板", "an"));
    assert_eq!(match_name("暗影石", "an"), Some(NameMatch::PinyinFull));
    assert_eq!(match_name("铝板", "lvban"), Some(NameMatch::PinyinFull));
    assert_eq!(match_name("铝板", "lüban"), Some(NameMatch::PinyinFull));
    assert_eq!(match_name("铝板", "lb"), Some(NameMatch::PinyinInitials));
    // 纯英文物品不做拼音拆词误配。
    assert_eq!(match_name("Iron Ingot", "ii"), None);
    assert_eq!(match_name("Iron Ingot", "iron"), Some(NameMatch::Literal));
    // 键名仍按字面匹配，且完全匹配优先级最高。
    assert_eq!(
        match_name_or_key("工作台", "workbench", "workbench"),
        Some(NameMatch::Exact)
    );
    assert_eq!(
        match_name_or_key("工作台", "workbench", "work"),
        Some(NameMatch::Literal)
    );
}

#[test]
fn polyphone_phrases_use_contextual_readings() {
    assert_eq!(
        syllables("重型装甲"),
        vec!["zhong", "xing", "zhuang", "jia"]
    );
    assert!(name_matches("重型装甲", "zhongxing"));
    assert!(name_matches("重型装甲", "zxzj"));
    assert!(!name_matches("重型装甲", "chongxing"));
    assert!(!name_matches("重型装甲", "cxzj"));

    assert_eq!(
        syllables("重铸融合台"),
        vec!["chong", "zhu", "rong", "he", "tai"]
    );
    assert!(name_matches("重铸融合台", "chongzhu"));
    assert!(name_matches("重铸融合台", "czrht"));
    assert!(!name_matches("重铸融合台", "zhongzhu"));

    assert!(name_matches("炮弹", "paodan"));
    assert!(name_matches("弹簧", "tanhuang"));
    assert!(!name_matches("弹簧", "danhuang"));

    assert!(name_matches("调度台", "diaodutai"));
    assert!(name_matches("调压器", "tiaoyaqi"));
    assert!(!name_matches("调压器", "diaoyaqi"));

    assert!(name_matches("长剑", "changjian"));
    assert!(name_matches("生长", "shengzhang"));
    assert!(name_matches("合金", "hejin"));
    assert!(name_matches("地壳", "diqiao"));
    assert!(name_matches("机壳", "jike"));
    assert!(name_matches("轧机", "zhaji"));
    assert!(name_matches("钻头", "zuantou"));
}

#[test]
fn lookup_search_and_query_rank_exact_and_literal_before_pinyin() {
    let reg = ItemRegistry::from_json(
        r#"{"items":[
            {"key":"gzt_tag","name":"信号牌","category":"material"},
            {"key":"workbench","name":"工作台","category":"block"},
            {"key":"adv_workbench","name":"高级工作台","category":"block"},
            {"key":"gz","name":"标识物","category":"material"}
        ]}"#,
    )
    .unwrap();
    let by_key_or_py: Vec<_> = search(&reg, "gz")
        .into_iter()
        .map(|id| reg.get(id).key.as_str())
        .collect();
    assert_eq!(
        by_key_or_py,
        vec!["gz", "gzt_tag", "adv_workbench", "workbench"]
    );

    let by_zh: Vec<_> = search(&reg, "工作台")
        .into_iter()
        .map(|id| reg.get(id).key.as_str())
        .collect();
    assert_eq!(by_zh, vec!["workbench", "adv_workbench"]);

    let by_disp: Vec<_> = search_with_names(&reg, "gzt", |id| {
        if reg.get(id).key == "gzt_tag" {
            "铜齿轮".into()
        } else {
            reg.get(id).name.clone()
        }
    })
    .into_iter()
    .map(|id| reg.get(id).key.as_str())
    .collect();
    assert_eq!(by_disp, vec!["gzt_tag", "adv_workbench", "workbench"]);

    let by_disp_py: Vec<_> = search_with_names(&reg, "tcl", |id| {
        if reg.get(id).key == "gzt_tag" {
            "铜齿轮".into()
        } else {
            reg.get(id).name.clone()
        }
    })
    .into_iter()
    .map(|id| reg.get(id).key.as_str())
    .collect();
    assert_eq!(by_disp_py, vec!["gzt_tag"]);

    let recipes = RecipeRegistry::from_json(&reg, r#"{"recipes":[]}"#).unwrap();
    let inv = Inventory::new(0);
    let meta: Vec<_> = reg
        .ids()
        .map(|id| ItemSearchMeta::from_def(reg.get(id)))
        .collect();
    let mut cache = CraftabilityCache::default();
    let hits: Vec<_> = filter_and_sort(
        &reg,
        &recipes,
        &inv,
        &meta,
        &SearchQuery::parse("gongzuotai"),
        CraftableFilter::All,
        CatalogSort::Registry,
        &[],
        &mut cache,
    )
    .into_iter()
    .map(|id| reg.get(id).key.as_str())
    .collect();
    assert_eq!(hits, vec!["adv_workbench", "workbench"]);
}
