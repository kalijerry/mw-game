//! `PlayerHost` 历练进度持久化回归测试。

use crate::player_host::PlayerHost;
use mw_items::{PlayerInv, PlayerProgress};
use std::sync::Arc;

#[test]
fn player_host_progress_round_trips_and_reads_legacy_json() {
    let (items, _) = crate::default_items().unwrap();
    let mut creative = PlayerInv::new();
    creative.sync(&items);
    let mut host = PlayerHost::new(Arc::new(items), creative);

    // 默认全零进度省略 progress 字段以兼容旧档。
    let legacy = host.encode();
    assert!(!legacy.contains("\"progress\""));

    let mut prog = PlayerProgress::default();
    prog.award_xp(125);
    prog.spend_xp(35);
    prog.bump_ench_nonce();
    host.set_progress(prog);
    let encoded = host.encode();
    assert!(encoded.contains("\"progress\""));

    let (items2, _) = crate::default_items().unwrap();
    let mut creative2 = PlayerInv::new();
    creative2.sync(&items2);
    let mut loaded = PlayerHost::new(Arc::new(items2), creative2);
    loaded.decode(&encoded).unwrap();
    assert_eq!(loaded.progress(), prog);
    loaded.decode(&legacy).unwrap();
    assert_eq!(loaded.progress(), PlayerProgress::default());
}
