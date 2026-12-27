//! 连接清单只在发版前严格核对（设 `MW_CHECK_WALK_LINKS`），平时过期只提示：
//! 它不随内容 PR 提交，重画造型或增减方块后本来就会过期。

use std::collections::BTreeMap;

/// 每个方块的条目。连接臂换成盒子内容再比：臂的编号随方块增减整体挪动。
fn entries(text: &str) -> BTreeMap<(&str, &str), String> {
    let mut arms = BTreeMap::new();
    let mut out = BTreeMap::new();
    for line in text.lines() {
        match line.split('\t').collect::<Vec<_>>().as_slice() {
            ["arm", id, dirs] => {
                arms.insert(*id, *dirs);
            }
            ["part", name, group, arm] => {
                let dirs = arms.get(arm).expect("连接臂要先于引用它的方块");
                out.insert(("part", *name), format!("{group} {dirs}"));
            }
            ["link", name, mask] => {
                out.insert(("link", *name), mask.to_string());
            }
            _ => panic!("无法识别的清单行：{line}"),
        }
    }
    out
}

/// 返回（写错的条目，落后的条目）。
fn compare(fresh: &str, saved: &str) -> (Vec<String>, Vec<String>) {
    let (fresh, saved) = (entries(fresh), entries(saved));
    let (mut wrong, mut stale) = (Vec::new(), Vec::new());
    for (key, value) in &fresh {
        match saved.get(key) {
            Some(old) if old != value => wrong.push(format!("{} {}", key.0, key.1)),
            Some(_) => {}
            None => stale.push(format!("缺 {} {}", key.0, key.1)),
        }
    }
    for key in saved.keys().filter(|key| !fresh.contains_key(*key)) {
        stale.push(format!("多 {} {}", key.0, key.1));
    }
    (wrong, stale)
}

pub fn check(path: &str, fresh: &str) {
    if std::env::var_os("MW_WRITE_SHAPES").is_some() {
        std::fs::write(path, fresh).unwrap();
    }
    let saved = std::fs::read_to_string(path).unwrap().replace('\r', "");
    let (wrong, stale) = compare(fresh, &saved);
    let strict = std::env::var_os("MW_CHECK_WALK_LINKS").is_some();
    if !strict && !(wrong.is_empty() && stale.is_empty()) {
        eprintln!("{path} 过期，发版前重新生成：写错 {wrong:?}，落后 {stale:?}");
    }
    assert!(
        !strict || (wrong.is_empty() && stale.is_empty()),
        "{path} 过期：写错 {wrong:?}，落后 {stale:?}"
    );
}

#[test]
fn compare_tells_wrong_entries_from_stale_ones() {
    let saved = "arm\t0\ta\npart\tx:old\t1\t0\nlink\tx:fence\t1\n";
    let fresh = "arm\t0\tb\narm\t1\ta\npart\tx:new\t1\t0\npart\tx:old\t1\t1\nlink\tx:fence\t1\n";
    let (wrong, stale) = compare(fresh, saved);
    assert!(wrong.is_empty(), "{wrong:?}");
    assert_eq!(stale, ["缺 part x:new"]);
    let (wrong, stale) = compare("link\tx:fence\t2\n", saved);
    assert_eq!(wrong, ["link x:fence"]);
    assert_eq!(stale, ["多 part x:old"]);
}
