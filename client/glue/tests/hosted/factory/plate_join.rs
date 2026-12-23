//! 压板线：拿着一件点在已放好的一件上，服务端把它接到线的空头。
use crate::creative;
use crate::vehicles::carry::plain;

#[test]
fn line_pieces_join_by_clicking_the_one_already_placed() {
    let mut w = plain();
    let b = &mut w.bench;
    creative(b);
    b.set([0, 1, 4], "base:mill_furnace").unwrap();
    b.beats(20).unwrap();
    let furnace = b.at(0, 1, 4);
    for piece in ["press_t5", "mill_stand", "mill_cooling", "mill_coiler"] {
        let id = b.block_id(&format!("base:{piece}"));
        b.hold(piece, 1).unwrap();
        b.aim([0.5, 1.6, 4.0]);
        b.click().unwrap();
        // 接在线的空头上，离点的那一格很远。
        b.until(piece, |b| {
            (-45..=45).any(|x| b.game.block(furnace.offset([x, 0, 0])) == Some(id))
        })
        .unwrap();
    }
}
