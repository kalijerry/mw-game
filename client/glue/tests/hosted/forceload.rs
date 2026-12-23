//! 指令加载票：关掉服务再开，票还在。
use super::{view, world, World};
use mw_net_glue::Stepper;

/// 发一行指令，返回服务端回的话。
fn ask(b: &mut Stepper, line: &str) -> String {
    let seen = b.net.replies.len();
    b.command(line.into(), |b| b.net.replies.len() > seen)
        .unwrap();
    let (ok, said) = b.net.replies[seen].clone();
    assert!(ok, "{line}: {said}");
    said
}

#[test]
fn forced_chunks_survive_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(11);
    ask(&mut b, "/forceload add 24 2 24 0 0");
    let listed = ask(&mut b, "/forceload list");
    assert!(listed.contains("(24,2,24)"), "{listed}");

    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    assert_eq!(ask(&mut b, "/forceload list"), listed);
    let found = ask(&mut b, "/forceload query 24 2 24");
    assert!(found.contains("forced by"), "{found}");
}
