use super::*;

/// 每处景观都摆得出来，重新打开后机位那一格没被挡住。
#[test]
fn every_vista_builds_and_reopens() {
    let root = std::env::temp_dir().join(format!("mw-vista-{}", std::process::id()));
    build_named("all", &root).unwrap();
    for v in Vista::ALL {
        let dir = root.join(v.slug());
        let eye = v.view().eye.map(|c| c.floor() as Coord);
        let service = crate::world::open(&dir).unwrap();
        let seen = service.stage(move |scene| {
            scene.load(eye, eye)?;
            scene.block(eye)
        });
        assert_eq!(seen.unwrap().as_deref(), Some("base:air"), "{}", v.slug());
        service.close();
    }
    assert!(build_named("nowhere", &root).is_err());
    assert!(build_named("all", &root).is_err(), "不能盖掉已有存档");
    std::fs::remove_dir_all(&root).unwrap();
}
