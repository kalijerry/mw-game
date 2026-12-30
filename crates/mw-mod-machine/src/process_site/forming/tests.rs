//! 验证成型车间的换模截止时刻能从存档恢复。

use super::{Catalog, Forming, MODES};
use mw_runtime::{Reader, Writer};
use std::sync::Arc;

#[test]
fn loading_a_change_keeps_its_original_deadline() {
    let catalog = Arc::new(Catalog {
        recipes: Default::default(),
        items: [None; MODES.len()],
    });
    let mut forming = Forming::new(catalog.clone());
    assert!(forming.prepare(Some(0), true, false, 0));
    assert!(!forming.prepare(Some(1), true, false, 8_000));
    assert!(!forming.prepare(Some(1), true, false, 10_000));
    assert_eq!(forming.next_event(), Some(13_000));

    let mut writer = Writer::new();
    forming.save(&mut writer);
    let data = writer.finish();
    let mut reader = Reader::new(&data);
    let mut restored = Forming::new(catalog);
    restored.load(&mut reader).unwrap();
    assert!(reader.is_empty());
    assert_eq!(restored.active, Some(0));
    assert_eq!(restored.next_event(), Some(13_000));

    assert!(!restored.prepare(Some(1), true, false, 12_999));
    assert!(restored.prepare(Some(1), true, false, 13_000));
    assert_eq!(restored.active, Some(1));
    assert_eq!(restored.next_event(), None);
}
