//! 模拟舱：档案加培养基出类群掉落物，档案原样返还；定位器、采样针和模拟舱做得出。
use mw_content::shard_items::sample_byproducts;

#[test]
fn every_archive_grows_something_and_comes_back() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let key = |id| items.get(id).key.clone();
    let pod: Vec<_> = recipes
        .all()
        .iter()
        .filter(|r| r.id.starts_with("shardm_pod_"))
        .collect();
    assert_eq!(pod.len(), 6);
    let returned = sample_byproducts(&|k: &str| items.id(k).is_some());
    for r in pod {
        let inputs: Vec<_> = r.ingredients().iter().map(|s| key(s.item)).collect();
        assert!(inputs.contains(&"culture_medium".to_owned()), "{}", r.id);
        let (_, archive, n) = returned.iter().find(|(id, _, _)| *id == r.id).unwrap();
        assert!(inputs.contains(archive) && *n == 1, "{}", r.id);
        assert_ne!(key(r.output.item), *archive);
    }
    for made in ["tool_sampling_needle", "tool_hive_locator", "sim_pod_t4"] {
        let id = items.id(made).unwrap();
        assert!(recipes.all().iter().any(|r| r.output.item == id), "{made}");
    }
}
