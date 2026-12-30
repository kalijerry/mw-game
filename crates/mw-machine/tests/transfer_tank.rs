//! `transfer_tank` 守恒、防混液、部分填充与双向并发无死锁回归测试。

use mw_logistics::store::Tank;
use mw_machine::transfer_tank;
use std::sync::{Arc, RwLock};
use std::thread;

fn tank(cap: u32, fluid: Option<(u32, u32)>) -> Arc<RwLock<Tank>> {
    let mut t = Tank::new(cap);
    if let Some((f, ml)) = fluid {
        assert_eq!(t.fill(f, ml).unwrap(), ml);
    }
    Arc::new(RwLock::new(t))
}

#[test]
fn transfer_tank_conserves_partial_fill_rejects_mismatch_and_skips_self() {
    let a = tank(1000, Some((1, 700)));
    let b = tank(500, Some((1, 200)));
    assert_eq!(transfer_tank(&a, &a), 0);
    assert_eq!(transfer_tank(&a, &b), 300);
    assert_eq!(a.read().unwrap().amount(), 400);
    assert_eq!(b.read().unwrap().amount(), 500);

    let other = tank(1000, Some((2, 100)));
    assert_eq!(transfer_tank(&a, &other), 0);
    assert_eq!(a.read().unwrap().amount(), 400);
    assert_eq!(other.read().unwrap().amount(), 100);
}

#[test]
fn transfer_tank_concurrent_opposite_directions_neither_deadlocks_nor_loses_fluid() {
    let a = tank(1000, Some((7, 600)));
    let b = tank(1000, Some((7, 400)));
    let (a1, b1) = (Arc::clone(&a), Arc::clone(&b));
    let (a2, b2) = (Arc::clone(&a), Arc::clone(&b));
    let t1 = thread::spawn(move || {
        for _ in 0..2000 {
            transfer_tank(&a1, &b1);
        }
    });
    let t2 = thread::spawn(move || {
        for _ in 0..2000 {
            transfer_tank(&b2, &a2);
        }
    });
    t1.join().unwrap();
    t2.join().unwrap();
    assert_eq!(
        a.read().unwrap().amount() + b.read().unwrap().amount(),
        1000
    );
}
