//! 雕琢工具的中英文提示一致，且写明平滑次数上限。

use mw_sculpt::MAX_SMOOTH_ITERATIONS;
use std::collections::{BTreeMap, BTreeSet};

fn parse_lang(text: &str) -> BTreeMap<&str, &str> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            map.insert(k.trim(), v.trim());
        }
    }
    map
}

fn placeholders(value: &str) -> BTreeSet<&str> {
    let mut set = BTreeSet::new();
    let mut rest = value;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        if let Some(close) = after.find('}') {
            set.insert(&after[..close]);
            rest = &after[close + 1..];
        } else {
            break;
        }
    }
    set
}

#[test]
fn sculpt_lang_entries_and_smooth_limit_hints_match() {
    let en = parse_lang(include_str!("../../../assets/packs/default/lang/en_us.txt"));
    let zh = parse_lang(include_str!("../../../assets/packs/default/lang/zh_cn.txt"));

    let en_keys: BTreeSet<_> = en
        .keys()
        .copied()
        .filter(|k| k.starts_with("play.sculpt."))
        .collect();
    let zh_keys: BTreeSet<_> = zh
        .keys()
        .copied()
        .filter(|k| k.starts_with("play.sculpt."))
        .collect();
    assert_eq!(en_keys, zh_keys, "play.sculpt.* keys diverged");
    for key in en_keys {
        assert_eq!(
            placeholders(en[key]),
            placeholders(zh[key]),
            "placeholder mismatch for {key}"
        );
    }

    let max_str = MAX_SMOOTH_ITERATIONS.to_string();
    assert!(en["play.sculpt.help"].contains(&max_str));
    assert!(zh["play.sculpt.help"].contains(&max_str));
}
