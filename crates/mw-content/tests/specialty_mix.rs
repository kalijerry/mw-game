//! 特产组合工序：同样的主料比常规做法出得多，而且不是任何产物的唯一来源。

#[test]
fn a_mix_beats_the_usual_route_and_is_never_the_only_one() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let mixes: Vec<_> = recipes
        .all()
        .iter()
        .filter(|r| r.id.contains("shardm_blend_"))
        .collect();
    assert_eq!(
        mixes.len(),
        15,
        "{:?}",
        mixes.iter().map(|r| r.id.clone()).collect::<Vec<_>>()
    );
    for mix in mixes {
        // 遗迹旧工艺每次要烧掉一张限量图纸，不算常规做法。
        let others: Vec<_> = recipes
            .all()
            .iter()
            .filter(|r| r.output.item == mix.output.item && !r.id.contains("shardm_blend_"))
            .filter(|r| !r.id.starts_with("ruins_"))
            .collect();
        assert!(!others.is_empty(), "{} 的产物只有这一条来路", mix.id);
        // 主料：组合里不是特产、也被常规做法用到的那一样。每份主料的产出要更高。
        for part in mix.ingredients() {
            if items.get(part.item).key.starts_with("specialty_") {
                continue;
            }
            let per = |count: u32, made: u32| f64::from(made) / f64::from(count);
            let usual = others
                .iter()
                .filter_map(|r| {
                    r.ingredients()
                        .iter()
                        .find(|i| i.item == part.item)
                        .map(|used| per(used.count, r.output.count))
                })
                .fold(0.0, f64::max);
            assert!(
                per(part.count, mix.output.count) > usual,
                "{} 不比常规省料",
                mix.id
            );
        }
    }
}
