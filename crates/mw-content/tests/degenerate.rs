//! 简并料链：从熔炼舱的炉灰一路做到超导线圈，超导线圈做储能塔的稳定器和七档能量口。

#[test]
fn ash_goes_all_the_way_to_the_vault_parts() {
    let (items, recipes) = mw_content::endgame_items().unwrap();
    let key = |id| items.get(id).key.as_str();
    // 每一步恰好一条做法，且吃到上一步的产物。
    let chain = [
        ("compressed_ash", "star_forge_ash", "dense_compressor"),
        ("degenerate_matter", "compressed_ash", "assembler"),
        ("superconductor_coil_t7", "degenerate_matter", "assembler"),
        ("vault_stabilizer", "superconductor_coil_t7", "assembler"),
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
