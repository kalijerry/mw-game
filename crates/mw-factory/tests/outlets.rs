use mw_factory::{
    Factory,
    Outlet::{Assembly, Press},
};
use serde_json::{json, Value};

fn line(units: u32) -> Factory {
    let mut line = Factory::default();
    line.command("order", units).unwrap();
    line
}

#[test]
fn dispatch_pause_does_not_strand_previous_parcel() {
    let mut f = line(300);
    f.command("advance", 12_000).unwrap();
    f.set_automatic(Press, false);
    f.command("advance", 25_000).unwrap();
    let v = f.view();
    assert_eq!(v["in_transit"], 0);
    assert_eq!(v["stock"], 100);
    assert_eq!(v["press_progress_ms"], 10_000);
    assert_eq!(v["orders"][0]["blocked_reason"], "press_auto_off");
    assert!(v["orders"][0]["eta_ms"].is_null());
    let mut f = Factory::restore(&f.save()).unwrap();
    assert!(!f.automatic(Press));
    f.command("links", 27).unwrap();
    assert_eq!(f.output_blocker(Press), Some("pipe_broken"));
    assert_eq!(f.view()["blocked_reason"], "pipe_broken");
    let held = f.save();
    assert!(f.eject_once(Press).is_err());
    assert_eq!(held, f.save());
    f.command("links", 31).unwrap();
    assert_eq!(f.output_blocker(Press), None);
    f.eject_once(Press).unwrap();
    assert_eq!(f.view()["in_transit"], 100);
    assert!(f.eject_once(Press).is_err());
    f.command("advance", 27_000).unwrap();
    assert_eq!(f.view()["stock"], 200);
    f.set_automatic(Press, true);
    assert_eq!(f.view()["orders"][0]["eta_ms"], 91_000);
    f.command("advance", 27_000).unwrap();
    assert_eq!(f.view()["stock"], 300);
}

#[test]
fn one_click_after_cancellation_credits_only_public_stock() {
    let mut f = line(100);
    f.set_automatic(Assembly, false);
    f.command("advance", 37_000).unwrap();
    assert_eq!(f.view()["blocked_reason"], "assembly_auto_off");
    assert_eq!(f.view()["assembly_progress_ms"], 12_000);
    assert_eq!(f.view()["stock"], 0);
    f.command("cancel", 1).unwrap();
    f.command("links", 23).unwrap();
    let mut f = Factory::restore(&f.save()).unwrap();
    assert_eq!(f.output_blocker(Assembly), Some("output_broken"));
    assert_eq!(f.view()["blocked_reason"], "output_broken");
    assert!(f.eject_once(Assembly).is_err());
    f.command("links", 31).unwrap();
    f.eject_once(Assembly).unwrap();
    assert!(f.eject_once(Assembly).is_err());
    assert_eq!(f.view()["stock"], 100);
    assert_eq!(f.view()["orders"][0]["delivered"], 0);
    assert_eq!(f.view()["orders"][0]["status"], "cancelled");
}

#[test]
fn manual_dispatch_respects_capacity_and_recovers_on_collection() {
    let mut f = line(10_100);
    f.command("advance", 1_237_000).unwrap();
    assert_eq!(f.view()["stock"], 10_000);
    f.set_automatic(Assembly, false);
    let snapshot = f.save();
    assert!(f.eject_once(Assembly).is_err());
    assert_eq!(f.save(), snapshot);
    f.command("collect", 50).unwrap();
    assert_eq!(f.output_blocker(Assembly), Some("warehouse_full"));
    assert_eq!(f.view()["blocked_reason"], "warehouse_full");
    assert!(f.eject_once(Assembly).is_err());
    assert_eq!(f.view()["stock"], 9950);
    f.command("collect", 50).unwrap();
    assert_eq!(f.output_blocker(Assembly), None);
    assert_eq!(f.view()["blocked_reason"], "assembly_auto_off");
    assert_eq!(f.view()["stock"], 9900);
    f.eject_once(Assembly).unwrap();
    assert_eq!(f.view()["stock"], 10_000);
    assert_eq!(f.view()["orders"][0]["status"], "complete");
}

#[test]
fn a_full_buffer_blocks_manual_press_dispatch_until_assembly_resumes() {
    let mut f = line(3_300);
    f.command("links", 29).unwrap();
    f.command("advance", 330_000).unwrap();
    f.set_automatic(Press, false);
    assert_eq!(f.output_blocker(Press), Some("queue_full"));
    let snapshot = f.save();
    assert!(f.eject_once(Press).is_err());
    assert_eq!(f.save(), snapshot);
    f.command("links", 31).unwrap();
    assert_eq!(f.output_blocker(Press), None);
    f.eject_once(Press).unwrap();
    assert!(f.eject_once(Press).is_err());
}

#[test]
fn automatic_state_preserves_old_checkpoint_format() {
    let mut f = line(100);
    let original = f.save();
    assert!(!original.contains("manual"));
    f.set_automatic(Assembly, false);
    let mut state: Value = serde_json::from_str(&f.save()).unwrap();
    assert_eq!(state["version"], 2);
    state["version"] = json!(1);
    assert!(Factory::restore(&state.to_string()).is_err());
    f.set_automatic(Assembly, true);
    assert_eq!(original, f.save());
}
