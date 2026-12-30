//! 进程内服务的回归：代玩摆下组装机、选择电解机配方、右键投料并取回成品。

use mw_autoplay::{bot::Bot, goals::Goal, know::How};
use mw_local_host::NewWorldSpec;
use mw_stream::StreamConfig;
use std::path::PathBuf;

const PRODUCT: &str = "electrolyzer_t3";
const SEED: i64 = 2026;
const KIT: &[Goal] = &[
    Goal {
        era: "回归",
        name: "设备和原料",
        items: &[
            ("assembler", 1),
            ("cable", 4),
            ("generator", 1),
            ("coal", 32),
            ("iron_plate", 8),
            ("gear", 12),
            ("circuit", 3),
            ("drive_shaft", 1),
        ],
        minutes: 10,
    },
    Goal {
        era: "回归",
        name: "电解机",
        items: &[(PRODUCT, 1)],
        minutes: 10,
    },
];

struct TestSave(PathBuf);

impl Drop for TestSave {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn right_click_feeds_gears_for_the_electrolyzer() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("assembler-feed-{}", std::process::id()));
    std::fs::create_dir(&dir).expect("创建回归临时存档目录");
    let save = TestSave(dir);
    let mut spec = NewWorldSpec::new(SEED);
    spec.preset = "flat".into();
    mw_local_host::create(&save.0, &spec).expect("创建超平坦世界");
    let mut bot = Bot::spawn(
        &save.0,
        SEED,
        StreamConfig {
            radius_h: 3,
            radius_v: 3,
            ..Default::default()
        },
    )
    .expect("连接进程内服务");
    bot.peaceful().expect("设置和平难度");
    bot.start_from(KIT, "电解机").expect("准备设备和原料");
    assert_eq!(bot.have(PRODUCT), 0);

    let recipe = bot
        .book
        .ways(PRODUCT)
        .iter()
        .find(|w| {
            matches!(&w.how, How::Machine(station, id)
                if station == "assembler" && id == "shardm_shell_electrolyzer_t3")
        })
        .expect("电解机的组装机配方")
        .clone();
    let gear_needed = recipe
        .inputs
        .iter()
        .find(|(item, _)| item == "gear")
        .expect("配方含齿轮")
        .1;
    let before = bot.have("gear");
    assert!(before > gear_needed, "应覆盖从一整叠齿轮分出部分投料");
    bot.pinned.insert(PRODUCT.into(), recipe);
    bot.diary.loud = true;
    bot.get(PRODUCT, 1).expect("摆设组装机并制作电解机");

    let at = bot.placed("assembler").expect("组装机已由代玩摆下");
    assert_eq!(mw_autoplay::rigs::strip_ns(bot.name(at)), "assembler");
    assert_eq!(bot.have("gear"), before - gear_needed);
    assert_eq!(bot.have(PRODUCT), 1);
}
