use super::*;

const SIZE: Vec2 = Vec2::new(900., 410.);
const RIGHT: Vec2 = Vec2::new(600., 200.);

fn after(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

#[test]
fn a_short_still_touch_is_a_tap_and_does_not_turn_the_view() {
    let (mut t, now) = (Touch::default(), Instant::now());
    assert_eq!(t.down(1, RIGHT, SIZE, &[], now), None);
    t.moved(1, RIGHT + Vec2::splat(3.));
    assert_eq!(t.take(now).look, Vec2::ZERO);
    assert_eq!(t.up(1, after(now, 100)), Some(Act::Use));
}

#[test]
fn dragging_turns_and_never_uses_or_digs() {
    let (mut t, now) = (Touch::default(), Instant::now());
    t.down(1, RIGHT, SIZE, &[], now);
    t.moved(1, RIGHT + Vec2::new(40., 0.));
    let held = t.take(after(now, 1000));
    assert!(held.look.x > 0. && !held.dig);
    assert_eq!(t.take(after(now, 1000)).look, Vec2::ZERO, "只算一次");
    assert_eq!(t.up(1, after(now, 1010)), None);
}

#[test]
fn holding_still_digs_until_lifted_even_while_turning() {
    let (mut t, now) = (Touch::default(), Instant::now());
    t.down(1, RIGHT, SIZE, &[], now);
    assert!(!t.take(after(now, 100)).dig);
    assert!(t.take(after(now, 300)).dig);
    t.moved(1, RIGHT + Vec2::new(40., 0.));
    assert!(t.take(after(now, 400)).dig);
    assert_eq!(t.up(1, after(now, 500)), None, "挖完抬手不再算点击");
    assert!(!t.take(after(now, 500)).dig);
}

#[test]
fn walking_and_turning_work_together() {
    let (mut t, now) = (Touch::default(), Instant::now());
    let left = Vec2::new(120., 300.);
    t.down(1, left, SIZE, &[], now);
    t.down(2, RIGHT, SIZE, &[], now);
    t.moved(1, left - Vec2::new(0., 200.));
    t.moved(2, RIGHT + Vec2::new(-30., 0.));
    let held = t.take(now);
    assert_eq!(held.walk, Vec2::new(0., 1.));
    assert!(held.sprint && held.look.x < 0.);
    t.cancel(1);
    assert_eq!(t.take(now).walk, Vec2::ZERO);
}

#[test]
fn buttons_rail_and_slots_win_over_looking() {
    let (mut t, now) = (Touch::default(), Instant::now());
    assert_eq!(
        t.down(1, Button::Jump.at(SIZE), SIZE, &[], now),
        Some(Act::Press(Button::Jump))
    );
    assert!(t.take(now).jump);
    assert_eq!(
        t.down(4, Button::Use.at(SIZE), SIZE, &[], now),
        Some(Act::Press(Button::Use))
    );
    let sneak = Button::Sneak.at(SIZE);
    t.down(2, sneak, SIZE, &[], now);
    t.up(2, now);
    assert!(t.take(now).sneak, "抬手后还潜行");
    t.down(2, sneak, SIZE, &[], now);
    assert!(!t.take(now).sneak);

    // 展开实用侧栏并触发副手/丢弃/聊天/大地图。
    assert_eq!(
        t.down(5, Button::More.at(SIZE), SIZE, &[], now),
        Some(Act::Press(Button::More))
    );
    assert!(t.rail_open);
    assert_eq!(
        t.down(6, Button::Map.at(SIZE), SIZE, &[], now),
        Some(Act::Press(Button::Map))
    );
    assert!(!t.rail_open, "点选实用按钮后自动收起侧栏");

    let slots = [(Vec2::new(300., 370.), 40.), (Vec2::new(340., 370.), 40.)];
    assert_eq!(
        t.down(3, Vec2::new(345., 380.), SIZE, &slots, now),
        Some(Act::Slot(1))
    );
    assert_eq!(t.up(3, now), None);
}

#[test]
fn vehicle_touch_mode_drives_steers_pitches_and_dismounts() {
    let (mut t, now) = (Touch::default(), Instant::now());
    t.set_vehicle(Some(Craft::Plane));
    let tr = throttle_rect(SIZE);
    let top_throttle = Vec2::new(tr.center().x, tr.top() + 8.0);
    assert_eq!(t.down(1, top_throttle, SIZE, &[], now), None);
    let btns = vehicle_buttons(Craft::Plane, SIZE);
    let steer_r = btns
        .iter()
        .find(|(b, _)| *b == VehicleBtn::SteerRight)
        .unwrap()
        .1
        .center();
    let pitch_up = btns
        .iter()
        .find(|(b, _)| *b == VehicleBtn::Primary)
        .unwrap()
        .1
        .center();
    let pitch_dn = btns
        .iter()
        .find(|(b, _)| *b == VehicleBtn::Secondary)
        .unwrap()
        .1
        .center();
    t.down(2, Vec2::new(steer_r.x, steer_r.y), SIZE, &[], now);
    t.down(3, Vec2::new(pitch_up.x, pitch_up.y), SIZE, &[], now);
    let held = t.take(now);
    assert!(held.walk.y > 0.7 && held.walk.x > 0.9 && held.jump && !held.sneak);
    t.up(3, now);
    t.down(4, Vec2::new(pitch_dn.x, pitch_dn.y), SIZE, &[], now);
    assert!(t.take(now).sprint);

    let dismount = btns
        .iter()
        .find(|(b, _)| *b == VehicleBtn::Dismount)
        .unwrap()
        .1
        .center();
    t.down(5, Vec2::new(dismount.x, dismount.y), SIZE, &[], now);
    assert!(t.take(now).sneak);
}

#[test]
fn all_touch_controls_meet_44pt_and_never_overlap_on_small_phones() {
    let sizes = [
        Vec2::new(568., 320.),
        Vec2::new(640., 340.),
        Vec2::new(800., 360.),
        Vec2::new(844., 390.),
        Vec2::new(854., 480.),
        Vec2::new(915., 412.),
    ];
    for size in sizes {
        let side = crate::overlay::mini_side(size.y);
        let map = Rect::from_min_max(
            pos2(size.x - side - 12. - 3., 12. - 3.),
            pos2(size.x - 12. + 3., 12. + side + 3.),
        );
        let slots = play::touch_slot_boxes((size.x, size.y), 0.);
        let hotbar_top = slots[0].0.y;
        assert!(
            slots[0].1 >= 36.0,
            "{size:?} 快捷栏单槽触控热区不足 36pt: {}",
            slots[0].1
        );
        for (rail, craft) in [
            (false, None),
            (true, None),
            (true, Some(Craft::Car)),
            (true, Some(Craft::Plane)),
        ] {
            let mut t = Touch {
                seen: true,
                rail_open: rail,
                ..Touch::default()
            };
            t.set_vehicle(craft);
            let rects = t.button_rects(size);
            for (i, a) in rects.iter().enumerate() {
                assert!(
                    a.width() >= mw_ui::tokens::TOUCH_TARGET_MIN
                        && a.height() >= mw_ui::tokens::TOUCH_TARGET_MIN,
                    "{size:?} 按钮热区不足 44pt: {a:?}"
                );
                assert!(
                    a.left() >= 0. && a.top() >= 0. && a.right() <= size.x && a.bottom() <= size.y,
                    "{size:?} 越界: {a:?}"
                );
                assert!(!a.intersects(map), "{size:?} {a:?} 与小地图重叠 {map:?}");
                assert!(
                    a.bottom() <= hotbar_top + 1.0,
                    "{size:?} {a:?} 与快捷栏重叠 hotbar_top={hotbar_top}"
                );
                for b in &rects[i + 1..] {
                    assert!(!a.intersects(*b), "{size:?} {a:?} 与 {b:?} 重叠");
                }
            }
        }
    }
}

#[test]
fn clearing_stops_everything() {
    let (mut t, now) = (Touch::default(), Instant::now());
    t.down(1, Button::Jump.at(SIZE), SIZE, &[], now);
    t.down(2, Button::Sneak.at(SIZE), SIZE, &[], now);
    t.clear();
    assert_eq!(t.take(now), Held::default());
    assert!(t.seen());
}
