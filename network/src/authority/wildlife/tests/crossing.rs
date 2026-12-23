//! 生物越过区块边界时，客户端不能把它漏掉。
use super::*;

/// 两批之间走过边界：先问的新区块里还没有它，后问的旧区块里已经没有它。补问一次就找回来。
#[test]
fn an_actor_crossing_between_batches_is_asked_for_again() {
    let (mut host, g, mut client) = fixture(1);
    poll(&mut host, &g, &mut client, &[A, B]);
    let seen = |c: &WildlifeClient| c.view().unwrap().actors.len();
    assert_eq!((seen(&client), client.take_astray()), (1, vec![]));

    poll(&mut host, &g, &mut client, &[B]);
    update(&mut host, -500);
    poll(&mut host, &g, &mut client, &[A]);
    assert_eq!(seen(&client), 0);
    let near = client.take_astray();
    assert_eq!(near, [B, A], "只补问看得见的区块");
    poll(&mut host, &g, &mut client, &near);
    assert_eq!(client.view().unwrap().actors[0].pos_mm[0], -500);
    assert_eq!(client.take_astray(), []);

    // 同一批里就搬过去的不用补问；看不见的区块不问。
    update(&mut host, 1_500);
    poll(&mut host, &g, &mut client, &[A, B]);
    assert_eq!(client.take_astray(), []);
    client.forget(B);
    update(&mut host, -500);
    poll(&mut host, &g, &mut client, &[A]);
    assert_eq!(client.take_astray(), [A]);
}
