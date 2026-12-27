//! 通过站点读环、投料和出货，覆盖读档、中断及泄放保护。
use mw_mod_magic::RiteAltar;
use mw_runtime::sites::world_link::{Stocked, WorldRequest};
use mw_runtime::sites::Site;

fn scan(a: &mut RiteAltar, stone: &str, extra: &str) {
    for request in a.view().requests {
        let WorldRequest::Read { id, offsets } = request else {
            panic!()
        };
        let id = id.to_string();
        let mut words = vec![id.as_str()];
        let ring = offsets
            .iter()
            .all(|[x, y, z]| *y == 0 && (7..=12).contains(&(x * x + z * z)));
        for [x, _, z] in offsets {
            words.push(if !ring {
                "?"
            } else {
                match (x, z) {
                    (0, 3) => stone,
                    (3, 0) | (-3, 0) => "base:ritual_offering_stand",
                    (0, -3) => extra,
                    _ => "base:ritual_circle_mark",
                }
            });
        }
        a.edit("world", &words).unwrap();
    }
}

#[test]
fn summon_or_interrupt_once() {
    let stone = "base:ritual_circle_r3";
    for (device, end, output) in [
        ("base:ritual_circle_mark", stone, "stable_core"),
        ("base:stability_press", stone, "stabilizer_brick"),
        ("base:free_essence_vent", "base:air", "ritual_trigger"),
        ("base:ritual_circle_mark", "base:air", ""),
    ] {
        let mut a = RiteAltar::place(&[]).unwrap();
        a.edit("plants", &["5", "2"]).unwrap();
        a.advance(0, 100_000, 0);
        scan(&mut a, stone, device);
        assert!(a.edit("store", &["ritual_trigger", "1"]).is_err());
        a.edit("store", &["herb_bundle", "1"]).unwrap();
        a.edit("store", &["ritual_trigger", "1"]).unwrap();
        assert_eq!(a.view().cur, 500);
        assert!(a.view().offerings.is_empty());
        assert!(a.view().stock().is_empty());
        let mut a = RiteAltar::decode(&a.encode()).unwrap();
        a.advance(100_000, 103_000, 0);
        scan(&mut a, end, device);
        if !output.is_empty() {
            assert_eq!(a.view().stock(), vec![(output.to_owned(), 1)]);
            a.edit("unload", &[output, "1"]).unwrap();
            assert!(a.edit("unload", &[output, "1"]).is_err());
        }
        assert!(a.view().stock().is_empty());
    }
}

#[test]
fn planner_reports_holes_and_a_pair_of_frames_takes_one_second() {
    let mut a = RiteAltar::place(&[]).unwrap();
    a.edit("store", &["ritual_planner", "1"]).unwrap();
    assert!(a.edit("store", &["ritual_planner", "1"]).is_err());
    a.advance(0, 3000, 0);
    scan(&mut a, "base:air", "base:instability_indicator");
    assert_eq!(a.view().ring_gaps().unwrap(), "1 / 0 / 0");
    assert_eq!(a.view().circle, 0);
    let mut t = mw_mod_magic::InfusionTable::place(&["3"]).unwrap();
    t.edit("store", &["infusion_pattern", "1"]).unwrap();
    t.edit("store", &["rod_bronze", "1"]).unwrap();
    assert!(t.edit("infuse", &["infusion_frame_t1"]).is_err());
    t.edit("store", &["rod_bronze", "1"]).unwrap();
    t.edit("infuse", &["infusion_frame_t1"]).unwrap();
    t.edit("fill", &["cast", "20"]).unwrap();
    t.advance(0, 1000, 0);
    assert_eq!(t.view().stock(), vec![("infusion_frame_t1".into(), 2)]);
}

#[test]
fn outer_pairs_control_yield_and_unread_chunks_suspend_settlement() {
    let mut a = RiteAltar::place(&[]).unwrap();
    a.edit("plants", &["5", "4"]).unwrap();
    a.edit("store", &["herb_bundle", "3"]).unwrap();
    for step in 0..4 {
        a.advance(step * 100_000, (step + 1) * 100_000, 0);
        for request in a.view().requests {
            let WorldRequest::Read { id, offsets } = request else {
                panic!()
            };
            let id = id.to_string();
            let mut words = vec![id.as_str()];
            let outer = offsets.len() == 40;
            for [x, _, z] in offsets {
                words.push(if !outer || step == 2 {
                    "?"
                } else {
                    match (x, z) {
                        (1, 7) => "base:ritual_circle_r7",
                        (-1, 7) => "base:instability_indicator",
                        (-7, 0) if step == 0 => "base:ritual_circle_mark",
                        (7, 0) | (-7, 0) | (0, 7) | (0, -7) => "base:ritual_offering_stand",
                        _ => "base:ritual_circle_mark",
                    }
                });
            }
            a.edit("world", &words).unwrap();
        }
        match step {
            0 => assert_eq!(a.view().accepts("ritual_trigger"), 0),
            1 => {
                assert_eq!(a.view().summon_status(), ("altar_meter", "2 / 6".into()));
                a.edit("store", &["ritual_trigger", "1"]).unwrap();
                assert_eq!(a.view().cur, 500);
            }
            2 => assert!(a.view().stock().is_empty()),
            _ => assert_eq!(a.view().stock(), vec![("stable_core".into(), 6)]),
        }
    }
}

#[test]
fn version_seven_has_no_pending_summon() {
    let a = RiteAltar::place(&[]).unwrap();
    let mut bytes = a.encode();
    bytes[0] = 7;
    bytes.truncate(bytes.len() - 10);
    assert_eq!(RiteAltar::decode(&bytes).unwrap(), a);
}
