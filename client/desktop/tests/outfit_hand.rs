//! 指定 MW_HAND_SHOTS 输出目录后，在同一机位拍五种手持姿势，含换装前后和恢复默认款的对照。
use std::path::PathBuf;
use std::process::Command;

#[test]
fn capture_first_person_outfits() {
    let Some(dir) = std::env::var_os("MW_HAND_SHOTS").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_mw-game"))
        .arg("--snapshot")
        .arg(dir.join("hand.png"))
        .env_remove("MW_AT")
        .env("MW_HAND_FILM", &dir)
        .env("MW_HAND_OUTFITS", "1")
        .env("MW_SEED", "4656")
        .status()
        .unwrap();
    assert!(status.success());
    for name in [
        "smith-empty",
        "dawnwing-empty",
        "smith-restored",
        "dawnwing-stone",
        "ranger-sword",
        "suit-bow",
        "ranger-bread",
    ] {
        let shot = dir.join(format!("{name}.png"));
        assert!(shot.metadata().unwrap().len() > 0, "缺少 {name}");
    }
    let read = |file: &str| std::fs::read(dir.join(file)).unwrap();
    let initial = read("smith-empty.png");
    assert!(initial != read("dawnwing-empty.png"), "换装后没有变化");
    assert!(initial == read("smith-restored.png"), "还原后画面有变化");
}
