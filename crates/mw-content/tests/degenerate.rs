//! 简并料链：从熔炼舱的炉灰一路做到超导线圈，超导线圈做储能塔的七档能量口。

#[test]
fn ash_goes_all_the_way_to_the_vault_parts() {
    let (items, recipes) = mw_content::endgame_items().unwrap();
    let key = |id| items.get(id).key.as_str();
    // 每一步恰好一条做法，且吃到上一步的产物。
    let chain = [
        ("compressed_ash", "star_forge_ash", "dense_compressor"),
        ("degenerate_matter", "compressed_ash", "assembler"),
        ("superconductor_coil_t7", "degenerate_matter", "assembler"),
        ("vault_port_t7", "superconductor_coil_t7", "assembler"),
    ];
    for (made, from, station) in chain {
        let ways: Vec<_> = (recipes.all().iter())
            .filter(|r| key(r.output.item) == made)
            .collect();
        assert_eq!(ways.len(), 1, "{made} 该有一条做法");
        assert_eq!(ways[0].station, station, "{made}");
        assert!(
            ways[0].ingredients().iter().any(|i| key(i.item) == from),
            "{made} 要吃 {from}"
        );
    }
}

#[test]
fn every_vault_tower_part_has_one_recipe_and_none_needs_the_star_forge_below_tier_seven() {
    let (items, recipes) = mw_content::endgame_items().unwrap();
    let key = |id| items.get(id).key.as_str();
    let mut parts: Vec<String> = vec!["vault_shell".into(), "vault_stabilizer".into()];
    parts.extend((1..=8).map(|n| format!("vault_layer_t{n}")));
    parts.extend((3..=6).map(|n| format!("vault_port_t{n}")));
    for part in parts {
        let ways: Vec<_> = (recipes.all().iter())
            .filter(|r| key(r.output.item) == part)
            .collect();
        assert_eq!(ways.len(), 1, "{part} 该有一条做法");
        let forge = |i: &str| i == "superconductor_coil_t7" || i == "degenerate_matter";
        assert!(
            !ways[0].ingredients().iter().any(|i| forge(key(i.item))),
            "{part}"
        );
    }
}
