use super::*;

#[test]
fn different_frame_rates_and_skipped_observations_preserve_production() {
    let run = |hz: u64, observe: bool| {
        let mut session = Session::new(true);
        let mut last = 0;
        for n in 1..=hz * 3 {
            let until = n * 1_000_000_000 / hz;
            session.tick(Duration::from_nanos(until - last), Motion::default());
            last = until;
            if n == hz {
                session.apply(Action::TogglePower).unwrap();
            }
            if n == hz * 2 {
                session.apply(Action::TogglePower).unwrap();
            }
            if observe && (n < hz || n > hz * 2) {
                let w = &session.world;
                session
                    .scene
                    .frame(w, &w.view(), w.eye, session.seconds, w.target());
            }
        }
        session.world.view()
    };
    let reference = run(1, false);
    assert_eq!(reference["now_ms"], 400_000);
    for hz in [30, 60, 144] {
        assert_eq!(run(hz, true), reference);
    }
}

#[test]
fn menu_freezes_but_order_book_runs_and_can_pause() {
    let mut s = Session::new(true);
    let start = s.world.view();
    let second = Duration::from_secs(1);
    s.apply(Action::Open(Panel::Menu)).unwrap();
    s.tick(second, Motion::default());
    assert_eq!(s.world.view(), start);
    s.apply(Action::Open(Panel::Orders)).unwrap();
    s.tick(second, Motion::default());
    assert_eq!(s.world.view()["now_ms"], 390_000);
    s.apply(Action::TogglePause).unwrap();
    s.tick(second, Motion::default());
    assert_eq!(s.world.view()["now_ms"], 390_000);
}

#[test]
fn confirmation_is_the_only_path_to_commit_and_does_not_repeat() {
    let mut session = Session::new(true);
    let before = session.world.save();
    for panel in [
        Panel::Orders,
        Panel::Amount,
        Panel::Confirm(500),
        Panel::Amount,
        Panel::Orders,
    ] {
        session.apply(Action::Open(panel)).unwrap();
        assert!(session.world.plan(500)["id"].is_number());
    }
    assert_eq!(session.world.save(), before);
    let commit = Action::Command("order", 500);
    assert!(session.apply(commit).is_err());
    session.apply(Action::Open(Panel::Confirm(500))).unwrap();
    assert!(session.apply(Action::Command("order", 600)).is_err());
    session.apply(commit).unwrap();
    assert_eq!(session.panel, Panel::Orders);
    assert!(session.apply(commit).is_err());
    assert_eq!(session.world.view()["orders"].as_array().unwrap().len(), 2);
}

#[test]
fn only_current_machine_receives_configuration() {
    use mw_scene::world::{Change, Channel, Face};
    let mut s = Session::new(true);
    assert!(s.aimed_panel().is_none());
    s.world.yaw = 0.;
    let machine = s.aimed_panel().unwrap();
    assert_eq!(machine, Panel::Machine([1, 0, 0], None));
    let cut = Action::Face(Face::Left, Change::Disable);
    assert!(s.apply(cut).is_err());
    let ports = Panel::Machine([1, 0, 0], Some(Channel::Item));
    s.apply(Action::Open(ports)).unwrap();
    s.apply(cut).unwrap();
    assert_eq!(s.world.links(), 27);
    s.apply(Action::ToggleOutput).unwrap();
    let v = s.world.panel_view();
    assert_eq!(v["press_auto"], true);
    assert_eq!(v["assembly_auto"], false);
    assert_eq!(ports.back(), machine);
    assert_eq!(machine.back(), Panel::Play);
    assert_eq!(Panel::Confirm(100).back(), Panel::Amount);
    assert_eq!(Panel::Amount.back(), Panel::Orders);
}
