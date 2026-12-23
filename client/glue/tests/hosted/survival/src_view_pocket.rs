//! 试验地块：`/dim pocket` 过去落在地板上，再回主世界（原单机用例，#3351）。
use super::misc_flat::wide;
use mw_net_glue::Stepper;
use mw_world::{BlockPos, BlockRegistry, AIR};

#[test]
fn a_player_lands_inside_the_plot_and_can_come_back() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, 5).unwrap();
    let mut b = Stepper::open(&dir, wide()).unwrap();
    let home = b.game.active_dimension().as_str().to_owned();
    b.command("/dim pocket".into(), |b| {
        !b.game.active_dimension().is_main()
    })
    .unwrap();
    // 格 (0,0) 的可用空间从 (32,64,32) 起：最底层是地板，下面是外壳，上面是空的。
    let floor = [63, 64, 65].map(|y| BlockPos::new(64, y, 64));
    b.beats_until("地块载入", 400, |b| {
        b.game.remote_ready() && floor.iter().all(|&p| b.game.block(p).is_some())
    })
    .unwrap();
    b.beats(40).unwrap();
    let name = |b: &Stepper, at| {
        let id = b.game.block(at).expect("已载入");
        b.game.registry().def(id).map(|d| d.name.clone()).unwrap()
    };
    assert_eq!(name(&b, floor[0]), "base:realm_seal_stone");
    assert_eq!(name(&b, floor[1]), "base:realm_gate_core");
    assert_eq!(b.game.block(floor[2]), Some(AIR));
    let feet = b.game.player().body.pos;
    assert!((feet.y - 65.0).abs() < 0.5, "站在地板上：{feet:?}");
    b.command(format!("/dim {home}"), |b| {
        b.game.active_dimension().is_main()
    })
    .unwrap();
}
