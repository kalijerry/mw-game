//! 机器查询失败时，无窗口宿主应把失败坐标去重记下，并在重查或收到成功回话时清掉。
use crate::world;
use mw_play::QuickReply;
use mw_world::BlockPos;

#[test]
fn unauthorized_machine_query_is_reported_and_deduplicated() {
    let mut w = world(7);
    let b = &mut w.bench;
    let far = [10_000, 0, 10_000];
    let other = [1, 2, 3];
    // 发起查询时应清掉同坐标旧回话，保留其他坐标。
    b.net.replaced.push((far, Some(vec![1])));
    b.net.replaced.push((other, Some(vec![2])));
    b.net.query_machine(far);
    assert_eq!(b.net.replaced, vec![(other, Some(vec![2]))]);

    b.until("machine query failure", |b| {
        b.net.machine_failed.contains(&far)
    })
    .expect("应收到失败的机器查询坐标");
    assert!(b.net.machine.is_none());
    assert_eq!(b.net.machine_failed.len(), 1);
    assert_eq!(
        b.game
            .remote_quick(BlockPos::new(far[0], far[1], far[2]), None),
        QuickReply::Open
    );

    // 再次查询同一坐标时先清掉旧的失败记录，再次失败仍保持去重。
    b.net.query_machine(far);
    assert!(!b.net.machine_failed.contains(&far));
    b.until("repeated machine query failure", |b| {
        b.net.machine_failed.contains(&far)
    })
    .expect("重查失败应再次记录");
    assert_eq!(b.net.machine_failed.len(), 1);
}

#[test]
fn send_remote_queries_clears_stale_failure_record() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set([1, 0, -1], "base:casting_bed").unwrap();
    let bed = b.at(1, 0, -1);
    let key = [bed.x, bed.y, bed.z];
    let seen = b.net.beds;
    b.net.machine_failed.insert(key);
    // 右键砂床会把查询压进 game.take_remote_queries()，经 Headless::send() 发出。
    b.aim([1.5, 0.5, -0.5]);
    b.click().unwrap();
    b.until("casting bed reply", |b| b.net.beds != seen)
        .expect("应收到砂床窗口回话");
    assert!(!b.net.machine_failed.contains(&key));
}
