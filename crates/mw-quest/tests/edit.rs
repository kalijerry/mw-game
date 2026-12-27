//! 游戏内编辑叠在默认层上：删掉的默认内容不再出现，写坏的改动整个拒绝。

use mw_quest::{edit_book, Edit, Layer};

fn defaults() -> Vec<Layer> {
    let text = r#"{"chapters": [{"id": "base:a", "title": "A"}], "quests": [
        {"id": "base:one", "chapter": "base:a", "title": "1", "tasks": [{"type": "check"}]},
        {"id": "base:two", "chapter": "base:a", "title": "2", "requires": ["base:one"],
         "tasks": [{"type": "check"}]}]}"#;
    vec![Layer::from_json(text).unwrap()]
}

#[test]
fn delete_drop_restore_and_refuse() {
    let delete = Edit::Delete {
        id: "base:a".into(),
    };
    let (layer, book) = edit_book(&defaults(), &Layer::default(), &delete).unwrap();
    assert_eq!(book.quests().count(), 0);
    // 默认层更新后删掉的章节仍不出现。
    let again = Layer::from_json(&layer.to_json()).unwrap();
    let (_, book) = edit_book(&defaults(), &again, &Edit::DropDefaults).unwrap();
    assert!(book.chapters().is_empty());
    let (layer, _) = edit_book(&defaults(), &again, &Edit::DropDefaults).unwrap();
    let (_, book) = edit_book(&defaults(), &layer, &Edit::RestoreDefaults).unwrap();
    assert_eq!(book.quests().count(), 2);

    let mut looped = book.quest("base:one").unwrap().clone();
    looped.requires = vec!["base:two".into()];
    let set = Edit::SetQuest {
        quest: Box::new(looped),
    };
    assert!(edit_book(&defaults(), &Layer::default(), &set).is_err());
}
