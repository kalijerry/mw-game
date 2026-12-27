//! 养蜂不是通关必做，但做了要更省：含矿蜂巢一张就够合一份金属粉。

/// 四份碎粉合一份粉。
const FINES_PER_DUST: u64 = 4;

#[test]
fn an_ore_comb_spins_into_a_whole_share_of_dust() {
    let data: serde_json::Value =
        serde_json::from_str(include_str!("../data/bee_items.json")).unwrap();
    let spins = data["spins"].as_array().unwrap();
    let ores: Vec<_> = spins
        .iter()
        .filter(|s| s[0].as_str().is_some_and(|k| k.starts_with("comb_ore_")))
        .collect();
    assert!(ores.len() >= 14);
    for spin in ores {
        assert!(spin[2].as_u64().unwrap() >= FINES_PER_DUST, "{spin}");
    }
}
