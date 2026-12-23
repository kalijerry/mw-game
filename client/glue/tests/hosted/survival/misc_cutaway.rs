//! 分层切开：只改画面网格，不改世界；切面以上点不中。
use super::misc_blast_kit::put;
use super::misc_flat::flat;
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::delta;

#[test]
fn cutting_hides_the_roof_from_picking_but_not_from_the_world() {
    let mut w = flat(101);
    let b = &mut w.bench;
    let low = b.at(4, 8, 0);
    let (x, y, z) = (low.x, low.y, low.z);
    let high = b.at(4, 14, 0).y;
    put(b, [4, 8, 0], "base:dirt");
    put(b, [4, 14, 0], "base:dirt");
    let dirt = b.block_id("base:dirt");
    let eye = Vec3::new(x as f32 + 0.5, y as f32 + 10., z as f32 + 0.5);
    let down = Vec3::NEG_Y;
    assert_eq!(b.game.pick_far(eye, down, 32.), Some([x, high, z]));

    // 屋顶先照常画出来：它可能独占一个区块，没画过就切开便无可重建。
    for _ in 0..100 {
        b.frame(FrameInput::default());
    }
    b.game.set_cutaway(Some(delta(y, 0) + 3));
    assert_eq!(b.game.pick_far(eye, down, 32.), Some([x, y, z]));
    assert_eq!(b.game.surface_below(x, z, y + 10, 20), Some(y));
    let roof_pos = b.at(4, 14, 0);
    assert_eq!(b.game.block(roof_pos), Some(dirt), "世界没变");
    // 屋顶所在区块的画面要重建出来，不能一直停在切开前的样子。
    let roof = [x, high, z].map(|v| v.div_euclid(16));
    let redrawn = (0..500).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        let out = b.game.frame(&FrameInput::default(), 0.016);
        out.meshes.iter().any(|m| m.key == roof.map(i64::from)) || out.removed.contains(&roof)
    });
    assert!(redrawn, "切开后屋顶区块没有重建网格");

    b.game.set_cutaway(None);
    assert_eq!(b.game.pick_far(eye, down, 32.), Some([x, high, z]));
}
