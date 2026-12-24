//! 操作追踪（#3845）：一次攻击和一次放方块，各步齐全、时间单调、同一编号。
use crate::{right_click, world};
use mw_net::optrace::{server_offset, summarize, Action, Button, OpSummary, Outcome};
use mw_play::RemoteCmd;
use std::time::{Duration, Instant};

/// 按时间顺序应该出现的步骤。
fn steps(o: &OpSummary) -> Vec<u64> {
    [o.press, o.queued, o.sent, o.reply, o.delivered]
        .into_iter()
        .map(|t| t.unwrap_or_else(|| panic!("缺步骤：{o:?}")))
        .collect()
}

#[test]
fn an_attack_and_a_placement_leave_complete_timelines() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.net.share_op_records();
    b.hold("dirt", 1).unwrap();
    b.aim([1.5, 0., 0.5]);
    b.net.ops().pressed(Button::Secondary);
    let above = b.at(1, 0, 0);
    right_click(b, above);
    // 打一个不存在的目标：走完整条路，服务端拒绝。
    b.net.ops().pressed(Button::Primary);
    let target = Some([1., 2., 3.]);
    b.net.command_seen(
        RemoteCmd::Attack {
            actor_id: 999_999,
            seen: None,
        },
        target,
    );
    b.settle().unwrap();
    b.beats(5).unwrap();
    // 记录每秒取一次。
    let asked = Instant::now();
    while b.net.ops().server_records().len() < 2 {
        assert!(
            asked.elapsed() < Duration::from_secs(10),
            "服务端记录没取回来"
        );
        std::thread::sleep(Duration::from_millis(100));
        b.beats(1).unwrap();
    }

    let events = b.net.ops().events();
    let ops = summarize(&events);
    let of = |action| {
        *ops.iter()
            .find(|o| o.action == action)
            .unwrap_or_else(|| panic!("没有记到 {action:?}：{ops:?}"))
    };
    let (place, attack) = (of(Action::Place), of(Action::Attack));
    for o in [place, attack] {
        let times = steps(&o);
        assert!(times.windows(2).all(|w| w[0] <= w[1]), "时间倒了：{o:?}");
        assert!(o.op != 0 && o.own.is_some() && o.target.is_some(), "{o:?}");
        // 带线上操作号的事件都是同一个号。
        let same = events.iter().filter(|e| e.trace == o.trace);
        assert!(same.clone().all(|e| e.op == 0 || e.op == o.op));
    }
    assert_eq!(place.outcome, Outcome::Applied);
    assert!(place.effect >= place.delivered, "{place:?}");
    assert_eq!(attack.outcome, Outcome::NotExecuted, "{attack:?}");
    assert_eq!(attack.target, target);
    let records = b.net.ops().server_records();
    let theirs = records
        .iter()
        .find(|r| r.op == attack.op)
        .expect("攻击的记录");
    assert_eq!(theirs.outcome, Outcome::NotExecuted);
    assert!(theirs.ended_us >= theirs.started_us && theirs.own.is_some());
    assert!(server_offset(&ops, &records).is_some(), "两端时钟对得上");
}
