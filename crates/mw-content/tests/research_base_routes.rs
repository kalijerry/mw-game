//! 研究配方只是更省的路线，组件线上的同一件产物不研究也得有做法。
//! 研究本身常要拿这件产物当样品，只剩研究配方就成了死锁。

#[test]
fn component_line_research_has_an_unlocked_route() {
    let (_, recipes) = mw_content::endgame_items().unwrap();
    let locked = |id: &str| id.starts_with("shardm_lab_");
    let missing: Vec<&str> = recipes
        .all()
        .iter()
        .filter(|r| locked(&r.id) && r.station.starts_with("component_line"))
        .filter(|r| {
            let same = |o: &&mw_items::Recipe| o.station == r.station && !locked(&o.id);
            !recipes.makers(r.output.item).iter().any(same)
        })
        .map(|r| r.id.as_str())
        .collect();
    assert!(missing.is_empty(), "只有研究配方能做：{missing:?}");
}
