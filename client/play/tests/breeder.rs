//! 核对接续章节和电站产物在玩家来源表里的可见性。
#![cfg(feature = "factory")]
use mw_packs::quests::{Book, Layer};

#[test]
fn cycle_continues_the_existing_chapter() {
    let mut layer = Layer::from_json(include_str!(
        "../../../crates/mw-packs/data/quests/machine/13-power-nuclear.json"
    ))
    .unwrap();
    layer.absorb(
        Layer::from_json(include_str!(
            "../../../crates/mw-packs/data/quests/machine/13-power-breeder.json"
        ))
        .unwrap(),
    );
    let (book, mut problems) = Book::build([&layer]);
    problems.extend(book.quality());
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(book.chapters().len(), 1);
    // 不写死任务数（去重会删任务），只看两层并进了同一章。
    let has = |id: &str| book.quests().any(|q| q.id == id);
    assert!(has("machine:dry_store"), "原有章节的任务还在");
    assert!(has("machine:cycle_first"), "增殖续篇的任务在");
}

#[test]
fn equipment_and_returns_have_sources() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    for key in [
        "source_rod_t1",
        "source_rod_t2",
        "source_rod_t3",
        "accelerator_t1",
        "accelerator_t2",
        "accelerator_t3",
        "rod_tongs",
        "regulator",
        "decay_pellet",
        "fuel_salt_processor_t4",
        "decay_generator_t1",
    ] {
        let id = items.id(key).expect(key);
        assert!(!recipes.makers(id).is_empty(), "{key}");
    }
    // 设备直接退回的物品由补充来源表提供。
    for key in [
        "fission_rod_spent",
        "source_rod_depleted",
        "decay_pellet_spent",
    ] {
        assert!(items.id(key).is_some(), "{key}");
        // 能合成的看配方；来源表只列配方之外的来历。
        let made = items
            .id(key)
            .is_some_and(|id| !recipes.makers(id).is_empty());
        assert!(made || !book.of(key).is_empty(), "{key}");
    }
}
