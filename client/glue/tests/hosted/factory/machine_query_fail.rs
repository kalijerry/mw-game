//! 机器查询失败时，无窗口宿主应把失败坐标记下，避免调用方一直傻等。
use crate::world;

#[test]
fn unauthorized_machine_query_is_reported_as_failed() {
    let mut w = world(7);
    let b = &mut w.bench;
    let far = [10_000, 0, 10_000];
    b.net.query_machine(far);
    b.until("machine query failure", |b| {
        b.net.machine_failed.contains(&far)
    })
    .expect("应收到失败的机器查询坐标");
    assert!(b.net.machine.is_none());
    // 再次查询同一坐标时先清掉旧的失败记录。
    b.net.query_machine(far);
    assert!(!b.net.machine_failed.contains(&far));
}
