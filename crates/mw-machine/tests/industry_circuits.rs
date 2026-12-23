//! Group `industry-circuits`: the shard lists exactly the planned ids, each once. The
//! plan is the only place that says how many there are; no number is repeated here.

use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "industry-circuits";

fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let plan = read("shard-plan.json");
    let plan = plan[GROUP].as_array().unwrap();
    let want: BTreeSet<String> = plan
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    assert!(!want.is_empty());
    assert_eq!(plan.len(), want.len(), "the plan names something twice");
    let shard = read(&format!("shards/{GROUP}/shard.json"));
    assert_eq!(shard["group"], GROUP);
    let list: Vec<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = list.iter().cloned().collect();
    assert_eq!(list.len(), have.len());
    assert_eq!(have, want);
}
