//! 核对两版任务书中的控制器目标。

use super::{default_layers, Book, Edition, Layer};

#[test]
fn controller_quests_use_available_lines() {
    use mw_packs::quests::Task;
    let mut layers = default_layers(|_| true).unwrap();
    let full = Book::build(&layers).0;
    let summit = full.quest("machine:ir_f_top").unwrap();
    assert_eq!(summit.tasks.len(), 2);
    for key in [
        "assembly_line_controller_t7",
        "component_line_controller_t7",
    ] {
        assert!(summit.tasks.iter().any(|task| matches!(
            task,
            Task::Submit { item, count: 2 } if item.accepts(key)
        )));
    }
    for text in Edition::Light.quest_layers() {
        layers.push(Layer::from_json(text).unwrap());
    }
    let light = Book::build(&layers).0;
    let quest = light.quest("light:fac_components").unwrap();
    assert!(matches!(
        quest.tasks.as_slice(),
        [Task::Place { block, count: 1 }] if block.accepts("component_line_controller_t3")
    ));
}
