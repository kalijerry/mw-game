//! 超平坦预设：新世界按预设钉选并生成平地，存档重开后预设不变。
use crate::view;
use mw_net_glue::Stepper;
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_play::FLAT_PRESET;
use mw_world::AIR;

#[test]
fn flat_world_is_pinned_flat_and_survives_reopen() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        preset: FLAT_PRESET.to_owned(),
        ..NewWorldSpec::new(5)
    };
    create_world_with(&dir, &spec).unwrap();
    for _ in 0..2 {
        let meta = mw_save::read_world_meta(&dir).unwrap();
        assert!(meta.records.values().any(|v| v == FLAT_PRESET));
        let mut b = Stepper::open(&dir, view()).unwrap();
        // 超平坦的出生高度就是地表那一层。
        let (top, above) = (b.at(3, 0, 3), b.at(3, 1, 3));
        b.until("地表到齐", |b| {
            b.game.block(top).is_some() && b.game.block(above).is_some()
        })
        .unwrap();
        assert_eq!(b.game.block(top), Some(b.block_id("base:grass")));
        assert_eq!(b.game.block(above), Some(AIR));
        b.close(&dir).unwrap();
    }
}
