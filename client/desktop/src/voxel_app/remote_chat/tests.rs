//! `remote_chat` 的测试。

use super::*;

#[test]
fn far_block_coordinates_are_sent_as_typed() {
    let parsed = mw_chat::parse("/setblock 5000000000 ~1 -3000000000 stone");
    let Ok(Command::SetBlock { at, .. }) = parsed else {
        panic!("{parsed:?}");
    };
    let got = block_at(at, [0.5, 64.0, 0.5]);
    assert_eq!(got, [5_000_000_000, 65, -3_000_000_000]);
}
