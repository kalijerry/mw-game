use super::*;
use mw_net_glue::Stepper;
use mw_stream::StreamConfig;

#[test]
fn walking_within_reach_keeps_the_chest_open_and_being_thrown_away_closes_it() {
    let dir = tempfile::tempdir().unwrap();
    mw_network::authority::create_world(dir.path(), 2026).unwrap();
    let view = StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut b = Stepper::open(dir.path(), view).unwrap();
    let chest = b.at(2, 0, 0);
    b.set([2, 0, 0], "base:chest").unwrap();
    b.beats(20).unwrap();
    let data = b.chest(chest).unwrap().expect("箱子内容");

    let mut vui = VoxelUi::new(&b.game).unwrap();
    vui.set_online(true);
    vui.adopt_remote_chest(&mut b.game, chest, &data, true)
        .unwrap();
    vui.close_if_left_behind(&b.game);
    assert!(vui.ui.window_open());

    let home = b.game.player().body.pos;
    b.game.player_mut().body.pos = home + glam::DVec3::new(-2.5, 0.0, 0.0);
    vui.close_if_left_behind(&b.game);
    assert!(vui.ui.window_open(), "还够得着");

    b.game.player_mut().body.pos = home + glam::DVec3::new(-10.0, 0.0, 0.0);
    vui.close_if_left_behind(&b.game);
    assert!(!vui.ui.window_open(), "够不着就关");
}
