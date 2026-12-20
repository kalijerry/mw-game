//! 重放摘要把维度和 `dim_epoch` 折进去：同一操作号换时代就冲突，同时代照常重放。
use mw_session::*;

const P: PlayerId = PlayerId(1);

#[test]
fn digest_depends_on_dimension_and_epoch() {
    let body = b"place 1 2 3 base:stone";
    let a = scoped_digest("base:overworld", 1, body);
    assert_eq!(a, scoped_digest("base:overworld", 1, body));
    assert_ne!(a, scoped_digest("base:overworld", 2, body));
    assert_ne!(a, scoped_digest("mod_x:far", 1, body));
    assert_ne!(a, digest(body));
    // 维度与业务字节之间有长度前缀，不会因拼接位置移动而撞车。
    assert_ne!(
        scoped_digest("a:b", 1, b"cd"),
        scoped_digest("a:bc", 1, b"d")
    );
}

#[test]
fn replay_with_another_epoch_conflicts() {
    let mut table = OpTable::default();
    let at = |epoch| scoped_digest("base:overworld", epoch, b"cmd");
    assert_eq!(table.admit(P, OpId(1), at(1)), Admit::New);
    table.commit(P, OpId(1), b"done".to_vec()).unwrap();
    match table.admit(P, OpId(1), at(1)) {
        Admit::Replay(receipt) => assert_eq!(receipt.to_bytes(), b"done"),
        other => panic!("{other:?}"),
    }
    assert_eq!(table.admit(P, OpId(1), at(2)), Admit::Conflict);
    assert_eq!(table.receipt(P, OpId(1), at(2)), None);
    assert!(table.receipt(P, OpId(1), at(1)).is_some());
}
