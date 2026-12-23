//! 指令冻结的昼夜只管这一次开服，重开后照常走。
use crate::{view, world, World};
use mw_net_glue::Stepper;

fn time(b: &mut Stepper) -> String {
    b.beats(10).unwrap();
    let seen = b.net.replies.len();
    b.command("/time query".into(), |b| b.net.replies.len() > seen)
        .unwrap();
    b.net.replies[seen].1.clone()
}

#[test]
fn frozen_daylight_is_not_saved() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    b.command("/time freeze on".into(), |_| true).unwrap();
    assert!(time(&mut b).contains("(frozen)"));
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    let now = time(&mut b);
    assert!(
        now.starts_with("time is ") && !now.contains("frozen"),
        "{now}"
    );
}
