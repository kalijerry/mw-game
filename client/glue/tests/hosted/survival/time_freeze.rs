//! 冻结时间只在这一次开服里有效，重开后时间照常走。
use crate::{view, world, World};
use mw_net_glue::Stepper;

/// 发一条时间指令，返回服务端的回话。
fn time(b: &mut Stepper, line: &str) -> String {
    let seen = b.net.replies.len();
    b.command(line.into(), |b| b.net.replies.len() > seen)
        .unwrap();
    let (ok, message) = b.net.replies[seen].clone();
    assert!(ok, "{line}: {message}");
    message
}

#[test]
fn a_frozen_clock_runs_again_after_reopening() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    time(&mut b, "/time freeze on");
    let frozen = time(&mut b, "/time query");
    assert!(frozen.contains("(frozen)"), "{frozen}");
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    b.beats(20).unwrap();
    let after = time(&mut b, "/time query");
    assert!(!after.contains("(frozen)"), "{after}");
}
