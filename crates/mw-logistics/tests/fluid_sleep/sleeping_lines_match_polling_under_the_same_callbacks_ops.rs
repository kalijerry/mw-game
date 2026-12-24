//! 从 `fluid_sleep` 拆出：`sleeping_lines_match_polling_under_the_same_callbacks`、`sleeping_lines_match_polling_when_each_drives_itself`、`stuck_and_idle_lines_report_no_event` 等。

use super::*;

#[test]
fn sleeping_lines_match_polling_under_the_same_callbacks() {
    compare_all(false);
}

#[test]
fn sleeping_lines_match_polling_when_each_drives_itself() {
    compare_all(true);
}

#[test]
fn stuck_and_idle_lines_report_no_event() {
    let tank = |cap, ml| {
        let mut t = Tank::new(cap);
        t.restore((ml > 0).then_some((1, ml)));
        Arc::new(RwLock::new(t))
    };
    let (full, sink, empty) = (tank(5_000, 5_000), tank(100, 100), tank(100, 0));
    let line = |src: &Shared<Tank>, dst: &Shared<Tank>| FluidLink {
        line: FluidLine::new(vec![FluidSegment::tier(0); 3]),
        src: src.clone(),
        dst: dst.clone(),
    };
    let mut set = LinkSet::new(Vec::new(), vec![line(&full, &sink), line(&empty, &sink)]);
    set.deliver(0);
    let mut now = 0;
    while let Some(t) = set.next_event_ms(now) {
        now = t;
        set.deliver(now);
        assert!(now < 60_000, "堵住的线没有休眠");
    }
    // 下游腾出空间后，下一个边界就继续交付。
    sink.write().unwrap().drain(60);
    let next = set.next_event_ms(now).expect("腾空后要醒来");
    assert_eq!(next, now + 50);
    set.deliver(next);
    assert_eq!(sink.read().unwrap().amount(), 90);
}

/// 改锁、拆箱和服务端镜像的换箱都要叫醒睡着的线。
#[test]
fn every_permission_change_wakes_a_sleeping_line() {
    let (a, b) = (BlockPos::new(0, 0, 0), BlockPos::new(0, 1, 0));
    for mirror in [false, true] {
        let owner = Ports::default();
        owner.update([0; 3], None);
        let ports = if mirror {
            owner.for_mirror()
        } else {
            owner.clone()
        };
        let tank = |ml: u32| {
            let mut t = Tank::new(100_000);
            t.restore((ml > 0).then_some((1, ml)));
            Arc::new(RwLock::new(t))
        };
        let (src, dst) = (tank(50_000), tank(0));
        let mut line = FluidLine::new(vec![FluidSegment::tier(0)]);
        line.bind_ports(ports.connect(a, b), None);
        let link = FluidLink {
            line,
            src,
            dst: dst.clone(),
        };
        let mut set = LinkSet::new(Vec::new(), vec![link]);
        let mut now = 0;
        let mut run = |set: &mut LinkSet| {
            let before = dst.read().unwrap().amount();
            for _ in 0..60 {
                now += 50;
                set.deliver(now);
            }
            dst.read().unwrap().amount() - before
        };
        assert!(run(&mut set) > 0);
        owner.update([0; 3], Some(&Lock::new(1)));
        run(&mut set);
        assert_eq!((run(&mut set), set.next_event_ms(0)), (0, None), "锁上");
        owner.update([0; 3], None);
        assert!(run(&mut set) > 0, "开锁后要恢复");
        owner.remove([0; 3]);
        run(&mut set);
        assert_eq!((run(&mut set), set.next_event_ms(0)), (0, None), "拆箱");
        if mirror {
            // 镜像留在原位，新箱放下就恢复。
            owner.update([0; 3], None);
            assert!(run(&mut set) > 0, "换箱后要恢复");
        }
    }
}
