//! 房主临时房间邀请码集成测试：有界生成、限次消费防重放、过期、吊销与防枚举限流。

use mw_local_host::invite::{
    InviteBook, RedeemLimiter, DEFAULT_INVITE_TTL_MS, MAX_ACTIVE_INVITES, MIN_INVITE_TTL_MS,
};

#[test]
fn invite_book_bounds_redeems_expires_and_revokes() {
    let mut book = InviteBook::default();
    let rec = book
        .generate_with_entropy([1, 2, 3, 4, 5], 1000, DEFAULT_INVITE_TTL_MS, 2)
        .unwrap();
    assert_eq!(rec.code.len(), 9);
    assert!(book.redeem(&rec.code.to_lowercase(), 1500));
    assert!(book.redeem(&rec.code, 2000));
    assert!(!book.redeem(&rec.code, 2500));
    assert!(book.active(2500).is_empty());

    let expiring = book
        .generate_with_entropy([9, 8, 7, 6, 5], 0, MIN_INVITE_TTL_MS, 4)
        .unwrap();
    assert!(!book.redeem(&expiring.code, MIN_INVITE_TTL_MS));

    let rev = book
        .generate_with_entropy([3, 3, 3, 3, 3], 0, DEFAULT_INVITE_TTL_MS, 4)
        .unwrap();
    assert!(book.revoke(&rev.code));
    assert!(!book.redeem(&rev.code, 100));

    for i in 0..MAX_ACTIVE_INVITES {
        book.generate_with_entropy([i as u8; 5], 0, DEFAULT_INVITE_TTL_MS, 1)
            .unwrap();
    }
    assert!(book
        .generate_with_entropy([99; 5], 0, DEFAULT_INVITE_TTL_MS, 1)
        .is_err());
    book.revoke_all();
    assert!(book.active(0).is_empty());
}

#[test]
fn limiter_blocks_enumeration_bursts() {
    let mut lim = RedeemLimiter::default();
    for _ in 0..5 {
        assert!(!lim.is_blocked("peer-a", 100));
        lim.record_failure("peer-a", 100);
    }
    assert!(lim.is_blocked("peer-a", 10_000));
    assert!(!lim.is_blocked("peer-a", 30_100));
}
