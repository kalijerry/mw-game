use super::*;

/// 每座厂区的方块都登记过，重新打开后第一个机位没被挡住，地面也在。
#[test]
fn every_campus_builds_and_reopens() {
    let root = std::env::temp_dir().join(format!("mw-campus-{}", std::process::id()));
    build_named("all", &root).unwrap();
    for (slug, text) in ALL {
        let view = parse(text).unwrap().views[0].to_owned();
        let n: Vec<f32> = view.split(' ').filter_map(|v| v.parse().ok()).collect();
        let ground = FLAT_SURFACE as Coord;
        let eye = BlockPos::new(n[0] as Coord, n[1] as Coord + ground, n[2] as Coord);
        let cfg = StreamConfig {
            radius_h: 2,
            radius_v: 2,
            threads: 2,
            ..StreamConfig::default()
        };
        let dir = root.join(slug);
        assert!(dir.join(VIEWS_FILE).is_file());
        let mut game = VoxelGame::open_with(&Models::default(), Some(dir), 1, cfg).unwrap();
        ctx::hover(&mut game);
        ctx::goto(&mut game, eye).unwrap();
        assert_eq!(game.block(eye), Some(AIR), "{slug}");
    }
    assert!(build_named("nowhere", &root).is_err());
    assert!(build_named("all", &root).is_err(), "不能盖掉已有存档");
    std::fs::remove_dir_all(&root).unwrap();
}
