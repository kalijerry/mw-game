//! 分级压制和约束烧结：哪些做法会裂、快慢差多少、缺陷怎么判。

use mw_endgame::dense_works::*;

fn rig(ovens: u32, field: bool) -> PressRig {
    PressRig {
        ovens,
        field,
        powered: true,
    }
}

fn plan(pure: bool, pace: Pace, relieve: bool, rig: PressRig) -> PressPlan {
    Press::new(0, pure, pace, relieve).plan(&rig).unwrap()
}

#[test]
fn skipping_relief_cracks_unless_a_field_holds_the_blank() {
    // 三级慢压：40、80、120；级间各放 20：40、60、80。
    assert_eq!(plan(true, Pace::Slow, false, rig(0, false)).cracks, Some(3));
    let eased = plan(true, Pace::Slow, true, rig(1, false));
    assert_eq!((eased.cracks, eased.peak), (None, 80));
    assert_eq!(eased.secs, 30 + 3 * 60 + 2 * 40);
    let held = plan(true, Pace::Slow, false, rig(0, true));
    assert_eq!((held.cracks, held.peak, held.secs), (None, 120, 210));
}

#[test]
fn two_fast_stages_need_both_relief_and_a_field() {
    for (ovens, field, relieve, cracks) in [
        (0, false, false, Some(2)),
        (1, false, true, Some(2)),
        (0, true, false, Some(2)),
        (1, true, true, None),
    ] {
        let p = plan(true, Pace::Fast, relieve, rig(ovens, field));
        assert_eq!(p.cracks, cracks, "{ovens} {field} {relieve}");
    }
    // 两座去应力炉换着用，退火时间减半。
    let best = plan(true, Pace::Fast, true, rig(2, true));
    assert_eq!(best.secs, 30 + 2 * 45 + 20);
}

#[test]
fn ordinary_powder_costs_more_and_leaves_less_margin() {
    let slow = plan(false, Pace::Slow, true, rig(1, false));
    assert_eq!((slow.cracks, slow.peak), (None, 95));
    let fast = plan(false, Pace::Fast, true, rig(1, true));
    assert_eq!((fast.cracks, fast.peak), (None, 140));
    for m in MATERIALS {
        assert!(m.powder(false) > 2 * m.powder(true), "{}", m.key);
        assert!(m.scrap() < m.powder(true), "{} 裂一次反而赚", m.key);
    }
}

#[test]
fn losing_the_field_or_the_oven_midway_matters() {
    let mut press = Press::new(0, true, Pace::Slow, false);
    let mut event = None;
    for s in 0..300 {
        // 第二级压完以后磁体回温。
        event = event.or(press.second(&rig(0, s < 160)));
    }
    assert_eq!(event, Some(PressEvent::Cracked));

    let mut press = Press::new(0, true, Pace::Slow, true);
    while !press.relieving() {
        assert_eq!(press.second(&rig(1, false)), None);
    }
    let before = press;
    assert_eq!(press.second(&rig(0, false)), None);
    assert_eq!(press, before, "炉子拆了就等着，不白压");
    assert_eq!(
        Press::new(0, true, Pace::Slow, true).plan(&rig(0, false)),
        None
    );
}

#[test]
fn plan_matches_running_second_by_second() {
    for pace in Pace::ALL {
        for (pure, relieve, ovens, field) in [
            (true, true, 1, false),
            (false, true, 2, true),
            (true, false, 0, true),
            (false, false, 0, false),
        ] {
            let rig = rig(ovens, field);
            let plan = plan(pure, pace, relieve, rig);
            let mut press = Press::new(0, pure, pace, relieve);
            let mut secs = 0;
            let event = loop {
                secs += 1;
                if let Some(e) = press.second(&rig) {
                    break e;
                }
            };
            assert_eq!(secs, plan.secs);
            assert_eq!(event == PressEvent::Cracked, plan.cracks.is_some());
        }
    }
}

fn furnace(cold: u64, field: bool, sensitive: u32, shields: u32) -> SinterRig {
    SinterRig {
        cold,
        field,
        sensitive,
        shields,
        powered: true,
    }
}

fn bake(sinter: &mut Sinter, rig: &SinterRig) -> (u32, Vec<SinterEvent>) {
    let mut events = Vec::new();
    for s in 1..2_000 {
        events.extend(sinter.second(rig));
        if let Some(SinterEvent::Done { .. } | SinterEvent::Scrapped) = events.last() {
            return (s, events);
        }
    }
    panic!("没烧完：{events:?}");
}

#[test]
fn neighbours_that_bend_the_field_cost_a_repress_or_the_blank() {
    let run = |rig: SinterRig| bake(&mut Sinter::new(0, Aim::Storage, None), &rig);
    let done = |repressed| SinterEvent::Done { repressed };
    assert_eq!(run(furnace(1_000, false, 0, 0)), (240, vec![done(false)]));
    assert_eq!(run(furnace(1_000, true, 1, 0)), (120, vec![done(false)]));
    assert_eq!(
        run(furnace(1_000, false, 1, 0)),
        (
            240 + REPRESS_SECS,
            vec![SinterEvent::Repressing, done(true)]
        )
    );
    assert_eq!(run(furnace(1_000, false, 3, 0)).1, [SinterEvent::Scrapped]);
    // 三块屏蔽板全挡住。
    assert_eq!(run(furnace(1_000, false, 3, 3)).1, [done(false)]);
}

#[test]
fn too_little_cooling_stops_the_furnace_and_some_leaves_defects() {
    let mut sinter = Sinter::new(0, Aim::Storage, None);
    let before = sinter;
    assert_eq!(sinter.second(&furnace(499, true, 0, 0)), None);
    assert_eq!(sinter, before);
    assert_eq!(furnace(500, true, 0, 0).verdict(), Verdict::Repress);
    assert_eq!(furnace(1_000, true, 0, 0).verdict(), Verdict::Pass);
}

#[test]
fn changing_orientation_takes_a_realignment() {
    let rig = furnace(1_000, true, 0, 0);
    let mut same = Sinter::new(0, Aim::Bearing, Some(Aim::Bearing));
    let mut changed = Sinter::new(0, Aim::Bearing, Some(Aim::Storage));
    assert_eq!(changed.left(&rig), 240);
    let (a, b) = (bake(&mut same, &rig), bake(&mut changed, &rig));
    assert_eq!((a.0, b.0), (120, 240));
    assert_eq!(b.1[0], SinterEvent::Realigned);
}

#[test]
fn only_materials_a_device_wants_take_a_second_orientation() {
    let of = |key: &str| MATERIALS.iter().find(|m| m.key == key).unwrap();
    assert!(of("iron").takes(Aim::Bearing) && !of("iron").takes(Aim::Thermal));
    assert!(of("zinc").takes(Aim::Thermal) && !of("zinc").takes(Aim::Bearing));
    assert!(MATERIALS.iter().all(|m| m.takes(Aim::Storage)));
}
