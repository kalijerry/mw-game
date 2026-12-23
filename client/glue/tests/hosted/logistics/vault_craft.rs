//! 终端合成区：料从网络扣，成品进背包；料不够整条拒绝。
use super::vault_kit::*;
use crate::world;
use mw_net::VaultOp;

fn craft(cell: &str, all: bool) -> VaultOp {
    let mut pattern: [Option<String>; 9] = Default::default();
    pattern[4] = Some(cell.into());
    VaultOp::Craft {
        pattern: Box::new(pattern),
        all,
    }
}

#[test]
fn crafting_at_the_terminal_takes_from_the_network() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let base = [-2, 0, 2];
    build(
        b,
        base,
        &[
            ([0, 0, 0], "base:vault_rack"),
            ([1, 0, 0], "base:vault_line_light"),
            ([2, 0, 0], "base:vault_line_light"),
            ([3, 0, 0], "base:vault_term"),
        ],
    );
    let (rack, term) = (b.at(-2, 0, 2), b.at(1, 0, 2));
    insert_disk(b, rack, "vault_disk_1", 0);
    stock(b, term, "log", 5);

    b.vault_op(term, craft("log", false)).unwrap();
    b.until("做一份", |b| b.count("plank") == 4).unwrap();
    assert_eq!(stored(b, term, "log"), 4);

    b.vault_op(term, craft("log", true)).unwrap();
    b.until("做到料光", |b| b.count("plank") == 20).unwrap();
    assert_eq!(stored(b, term, "log"), 0);

    assert!(
        b.vault_op(term, craft("log", false)).is_err(),
        "没料不该做成"
    );
    assert_eq!(b.count("plank"), 20);
}
