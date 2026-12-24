//! 发电机窗口：装进服务端内容后开出燃料窗口，按 Esc 关闭。

use super::*;
use mw_play::GeneratorWindow;
use mw_world::Coord;

#[test]
fn a_generator_opens_a_fuel_window() {
    let mut g = crate::test_world::standing();
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as Coord + 2, feet.y as Coord, feet.z as Coord);
    let gen = g.registry().lookup("base:generator").unwrap();
    g.set_block(at, gen);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.local.online = true;
    let ctx = egui::Context::default();
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    let mut win = remote::window(&[], &[]);
    win.generator = Some(GeneratorWindow {
        output: (0, 10),
        free: false,
        fuel: (0, 1_000),
        fuel_items: vec![("coal".into(), 1_000)],
    });
    vui.adopt_remote_machine(&g, at, &win.encode(), true)
        .unwrap();
    assert!(vui.ui.machine_open());
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    assert!(vui.ui.machine_open(), "窗口保持打开");
    vui.run(&mut g, &ctx, sized(escape()), &|_| {});
    assert!(!vui.ui.machine_open());
}
