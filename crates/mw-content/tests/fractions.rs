//! 减压塔有自己的工序；每种石油馏分在发电之外还有两处用途。

use serde_json::Value;

const FILES: &[&str] = &[
    include_str!("../data/topics/fractions.json"),
    include_str!("../data/shell_chem.json"),
    include_str!("../data/residue_chem.json"),
    include_str!("../data/topics/catalytic.json"),
    include_str!("../data/power_shard.json"),
];

fn recipes() -> Vec<Value> {
    let parse = |text: &&str| {
        let file: Value = serde_json::from_str(text).unwrap();
        file["fluid_recipes"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    FILES.iter().flat_map(parse).collect()
}

#[test]
fn every_fraction_has_two_uses() {
    let all = recipes();
    let fractions = ["light_oil", "diesel", "gasoline", "lube_base", "bitumen"];
    for fraction in fractions {
        let takes = |r: &&Value| r["inputs"].to_string().contains(&format!("\"{fraction}\""));
        assert!(all.iter().filter(takes).count() >= 2, "{fraction}");
    }
}

#[test]
fn only_the_vacuum_tower_gives_lube_base() {
    let all = recipes();
    let gives = |r: &&Value| r["outputs"].to_string().contains("\"lube_base\"");
    let stations: Vec<_> = all.iter().filter(gives).map(|r| &r["station"]).collect();
    assert_eq!(stations.len(), 4);
    assert!(stations.iter().all(|s| *s == "vacuum_tower"));
}
