//! 做得出来的流体都要有地方去：进某条工序、当发电燃料、能烧掉或倒掉，或被某个玩法代码直接消耗。
//! 数据文件从目录里读，新加的专题不用来这里登记。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

/// 不写在数据表里、由玩法代码直接消耗的流体。
const USED_BY_CODE: &[&str] = &[
    // 冷却器：`content_cooler.rs`。
    "coolant",
    // 解算柜的冷却回路：`mw-mod-endgame-site` 的 `resolver_parts.rs`。
    "resolver_medium_gas",
    // 生物厂的提纯工位：`mw-factory-host` 的 `plants/bio.rs`。
    "enzyme_broth",
    // 造纸厂的蒸煮锅：`mw-factory-host` 的 `plants/paper.rs`。
    "white_liquor",
    // 萃取塔的定向介质：`mw-mod-machine` 的 `process_site/deposit_extractor.rs`。
    "extractor_focus_medium",
];

#[derive(Default)]
struct Flows {
    /// 流体和做出它的数据文件。
    made: BTreeMap<String, String>,
    used: BTreeSet<String>,
}

impl Flows {
    fn walk(&mut self, v: &Value, file: &str) {
        match v {
            Value::Object(map) => {
                if map.contains_key("station") {
                    self.used.extend(names(map.get("inputs")));
                    for key in names(map.get("outputs")) {
                        self.made.insert(key, file.to_owned());
                    }
                }
                if let Some(Value::Object(fuels)) = map.get("fuels") {
                    self.used.extend(fuels.keys().cloned());
                }
                for list in ["flare", "dump_fluids"] {
                    let keys = map.get(list).and_then(Value::as_array);
                    let keys = keys.into_iter().flatten().filter_map(Value::as_str);
                    self.used.extend(keys.map(str::to_owned));
                }
                map.values().for_each(|v| self.walk(v, file));
            }
            Value::Array(list) => list.iter().for_each(|v| self.walk(v, file)),
            _ => {}
        }
    }

    fn read(&mut self, dir: &Path) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "json") {
                let text = std::fs::read_to_string(&path).unwrap();
                let file = path.file_name().unwrap().to_string_lossy();
                self.walk(&serde_json::from_str(&text).unwrap(), &file);
            }
        }
    }
}

/// `[["名字", 毫升], …]` 里的名字。
fn names(list: Option<&Value>) -> Vec<String> {
    let entries = list.and_then(Value::as_array).into_iter().flatten();
    entries
        .filter_map(|e| e.get(0).and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_fluid_a_recipe_makes_has_somewhere_to_go() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
    let mut flows = Flows::default();
    flows.read(&data);
    flows.read(&data.join("topics"));
    assert!(flows.made.len() > 150, "只读到 {} 种", flows.made.len());
    let stuck: Vec<_> = flows
        .made
        .iter()
        .filter(|(key, _)| !flows.used.contains(*key) && !USED_BY_CODE.contains(&key.as_str()))
        .collect();
    assert!(stuck.is_empty(), "没有去处的流体：{stuck:?}");
}
