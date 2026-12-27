//! 放置类任务打得上勾：服务端按手里的物品键记数，只认名字以它开头的方块（朝向、上下半扇）。
//! 所以任务点名的每个键都要对得上这样一个方块。

use mw_packs::quests::{default_layers, Task};
use mw_world::{BlockId, BlockRegistry};

#[test]
fn every_place_task_names_a_block_a_player_can_put_down() {
    let blocks = mw_play::default_blocks().unwrap();
    let names: Vec<&str> = (1..blocks.len() as u32)
        .filter_map(|id| Some(blocks.def(BlockId(id))?.name.as_str()))
        .collect();
    let mut missing = Vec::new();
    for layer in default_layers(|_| true).unwrap() {
        for quest in &layer.quests {
            for task in &quest.tasks {
                let Task::Place { block, .. } = task else {
                    continue;
                };
                for key in block.all() {
                    let want = format!("base:{key}");
                    if !names.iter().any(|n| n.starts_with(&want)) {
                        missing.push(format!("{} -> {key}", quest.id));
                    }
                }
            }
        }
    }
    assert!(missing.is_empty(), "放下去记不上的任务：{missing:#?}");
}
