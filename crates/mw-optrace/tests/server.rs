//! 服务端记录：编码往返，以及并进文本后能看出慢在哪、为什么被拒。

use mw_optrace::text::{Header, Limits};
use mw_optrace::*;

fn event(kind: Kind, t_us: u64, outcome: Outcome) -> Event {
    let mut e = Event::new(kind, 1, Action::Attack);
    (e.t_us, e.op, e.outcome) = (t_us, 9, outcome);
    e
}

/// 打怪没打中：上行和下行各 150 毫秒，服务端排队 40、判定 1，超出触达。
fn record() -> ServerOp {
    ServerOp {
        op: 9,
        received_us: 1_160_000,
        started_us: 1_200_000,
        ended_us: 1_201_000,
        game_ms: 5_000,
        action: Action::Attack,
        outcome: Outcome::NotExecuted,
        cooldown_left_ms: Some(0),
        own: Some([0., 0., 0.]),
        target: Some([6., 0., 0.]),
        reject: Some(Reject {
            rule: 1,
            actual: 6_000.,
            limit: 5_500.,
            object: 3,
        }),
    }
}

#[test]
fn records_survive_encoding() {
    let mut bare = record();
    (bare.own, bare.target, bare.reject, bare.cooldown_left_ms) = (None, None, None, None);
    let all = [record(), bare];
    assert_eq!(decode_server(&encode_server(&all)).unwrap(), all);
    assert!(decode_server(&[0; SERVER_RECORD_BYTES + 1]).is_err());
    let events = [event(Kind::Sent, 10, Outcome::None)];
    let file = decode(&encode_with_server(7, &events, &all)).unwrap();
    assert_eq!((file.events.len(), file.server.len()), (1, 2));
    assert!(decode(&encode(7, &events)).unwrap().server.is_empty());
}

#[test]
fn text_says_where_the_time_went_and_why_it_missed() {
    let events = [
        event(Kind::Queued, 0, Outcome::None),
        event(Kind::Sent, 10_000, Outcome::None),
        // 服务端钟比客户端快 1 秒：往返 341，扣掉服务端的 41。
        event(Kind::Reply, 351_000, Outcome::NotExecuted),
    ];
    let records = [record()];
    let ops = summarize(&events);
    assert_eq!(server_offset(&ops, &records), Some(1_000_000));
    let file = decode(&encode_with_server(0, &events, &records)).unwrap();
    let text = report(&file, Header::default(), &Query::default())
        .render(&Limits::default(), &Default::default());
    for part in [
        "net_up=150ms",
        "srv_queue=40ms",
        "srv_run=1.0ms",
        "net_down=150ms",
        "slowest_step=net_up",
        "srv_dist=",
        "rule=out_of_reach",
        "code=attack_refused count=1 total=1 rule=out_of_reach",
    ] {
        assert!(text.contains(part), "缺 {part}：\n{text}");
    }
}
