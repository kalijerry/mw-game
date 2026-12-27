use super::*;
use mw_mod_dense::{Press, PressRig, PressSet, Sinter, SinterRig};

fn press_reading(set: PressSet, job: Option<Press>, wait: Option<Wait>) -> DenseReading {
    let rig = PressRig {
        ovens: 1,
        field: false,
        powered: true,
    };
    let work = Ok(PressReading {
        set,
        job,
        rig,
        plan: job.unwrap_or(set.start()).plan(&rig),
        powder: 640,
        sleeves: 1,
    });
    DenseReading {
        work,
        wait,
        made: 0,
    }
}

fn furnace_reading(rig: SinterRig, job: Option<Sinter>, wait: Option<Wait>) -> DenseReading {
    let work = Err(FurnaceReading {
        aim: Aim::Bearing,
        last: None,
        job,
        rig,
    });
    DenseReading {
        work,
        wait,
        made: 0,
    }
}

fn field(sensitive: u32) -> SinterRig {
    SinterRig {
        cold: 1_000,
        field: false,
        sensitive,
        shields: 0,
        powered: true,
    }
}

fn of(p: &SitePage, key: &str) -> Option<SiteValue> {
    p.rows.iter().find(|r| r.0 == key).map(|r| r.1.clone())
}

fn puts(p: &SitePage) -> Vec<String> {
    let keys = p.actions.iter();
    let puts = keys.filter_map(|a| crate::parse_put(&a.key));
    puts.map(|(k, _)| k.to_owned()).collect()
}

#[test]
fn the_press_says_beforehand_whether_the_blank_will_crack() {
    let words = |s: &str| Some(SiteValue::Text(s.into()));
    let good = dense_works_page(&press_reading(PressSet::default(), None, None));
    // 三级慢压、一座去应力炉：最高 80，能扛 100。
    assert_eq!(of(&good, "dw_peak"), words("80 / 100"));
    assert_eq!(of(&good, "dw_need"), words("640 / 1000"));
    assert_eq!(of(&good, "dw_cracks"), None);
    assert_eq!(puts(&good), ["clean_iron", "powder_sleeve"]);

    let hasty = PressSet {
        ordinary: true,
        skip_relief: true,
        ..PressSet::default()
    };
    let bad = dense_works_page(&press_reading(hasty, None, None));
    assert_eq!(of(&bad, "dw_cracks"), words("3"));
    assert_eq!(of(&bad, "dw_need"), words("640 / 2500"));
    assert_eq!(puts(&bad), ["iron_dust", "powder_sleeve"]);
}

#[test]
fn the_furnace_takes_only_blanks_that_suit_the_chosen_orientation() {
    let p = dense_works_page(&furnace_reading(field(1), None, None));
    assert_eq!(
        puts(&p),
        ["iron", "copper", "quartz", "coal"].map(|k| format!("dense_blank_{k}"))
    );
    assert_eq!(
        of(&p, "dw_outcome"),
        Some(SiteValue::Key("dw_repress".into()))
    );
}

/// 每种状态、行和按钮在两份语言表里都有字，否则窗口只显示键名。
#[test]
fn every_state_row_and_button_has_words() {
    let mut all = Vec::new();
    let waits = [
        Wait::Full,
        Wait::Powder,
        Wait::Sleeve,
        Wait::Oven,
        Wait::Blank,
        Wait::Unsuited,
        Wait::Cooling,
        Wait::Power,
    ];
    for wait in waits {
        all.push(press_reading(PressSet::default(), None, Some(wait)));
        all.push(furnace_reading(field(0), None, Some(wait)));
    }
    for material in 0..MATERIALS.len() as u8 {
        let set = PressSet {
            material,
            ordinary: true,
            pace: Pace::Fast,
            skip_relief: true,
        };
        all.push(press_reading(set, Some(set.start()), None));
        let mut job = Sinter::new(material, Aim::Storage, Some(Aim::Thermal));
        all.push(furnace_reading(field(3), Some(job), None));
        (job.realign, job.repress) = (0, 5);
        all.push(furnace_reading(field(0), Some(job), None));
    }
    let mut job = PressSet::default().start();
    assert!(job.set_step_code(2));
    all.push(press_reading(PressSet::default(), Some(job), None));
    let mut magnet = field(0);
    magnet.field = true;
    all.push(furnace_reading(magnet, None, None));
    for lang in [
        include_str!("../../../../../../assets/packs/default/lang/zh_cn.txt"),
        include_str!("../../../../../../assets/packs/default/lang/en_us.txt"),
    ] {
        let has = |key: String| {
            let line = format!("{key} = ");
            assert!(lang.lines().any(|l| l.starts_with(&line)), "缺 {line}");
        };
        for p in all.iter().map(dense_works_page) {
            has(format!("ui.site.title.{}", p.kind));
            for (key, value) in &p.rows {
                has(format!("ui.site.row.{key}"));
                if let SiteValue::Key(word) = value {
                    has(format!("ui.site.value.{word}"));
                }
            }
            for a in p.actions.iter().filter(|a| a.key.starts_with("dense_")) {
                has(format!("ui.site.act.{}", a.key));
            }
        }
    }
}
