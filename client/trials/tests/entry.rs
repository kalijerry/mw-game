//! 进场指令：客户端搭场景的也要让服务端把人放到站位上。

#[test]
fn sky_towers_entry_moves_the_player_to_the_open_ground_south_of_the_towers() {
    let commands = mw_trials::find("sky_towers").unwrap().commands();
    assert!(
        commands.iter().any(|c| c == "/tp -51.5 65.05 120.5"),
        "{commands:?}"
    );
}
