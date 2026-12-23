//! 在脚边合出双份半砖的帮手。
use mw_net_glue::Stepper;

/// 在脚边放一格双份木半砖：先放单层，再往上合一块（`/setblock` 不认状态变体名）。
pub(super) fn double_slab(b: &mut Stepper, rel: [i32; 3]) {
    b.set(rel, "base:plank_slab").unwrap();
    b.hold("plank_slab", 1).unwrap();
    let [x, y, z] = rel.map(|v| v as f32);
    b.aim([x + 0.5, y + 0.5, z + 0.5]);
    b.click().unwrap();
    let at = b.at(rel[0], rel[1], rel[2]);
    let full = b.block_id("base:plank_slab:double");
    b.until("合成双份", |b| {
        b.game.block(at) == Some(full) && b.count("plank_slab") == 0
    })
    .unwrap();
}
