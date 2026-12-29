//! 堆肥桶填充、成熟、比较器模拟信号与 v1 编码持久化单元测试。

use super::growth::GrowHost;
use super::*;
use crate::{
    decode_v1, encode_v1, CompostOutcome, PhysicsState, COMPOSTER_BLOCK, COMPOSTER_FULL,
    COMPOSTER_READY, RANDOM_TICK_STEP_MS,
};

#[test]
fn composter_fills_settles_yields_signal_and_persists() {
    let mut host = GrowHost::new();
    let pos: Pos = [3, 0, 3];
    host.put(pos, COMPOSTER_BLOCK);
    let mut state = PhysicsState::new();
    state.set_random_seed(1);
    assert_eq!(state.composter_signal(pos), 0);
    assert_eq!(
        state.composters_mut().add_item(pos, "stone", 1, 1),
        CompostOutcome::Rejected
    );
    let mut salt = 1u64;
    while state.composter_level(pos) < COMPOSTER_FULL {
        state.composters_mut().add_item(pos, "bread", 1, salt);
        salt += 1;
    }
    assert_eq!(state.composter_signal(pos), COMPOSTER_FULL);
    let loaded = vec![[0, 0, 0]];
    state.advance_random_ticks(&host, RANDOM_TICK_STEP_MS, None, &loaded, false);
    assert_eq!(state.composter_level(pos), COMPOSTER_READY);
    assert_eq!(state.composter_signal(pos), COMPOSTER_READY);

    let encoded = encode_v1(&state);
    let mut restored = decode_v1(&encoded).unwrap();
    assert_eq!(restored.composter_signal(pos), COMPOSTER_READY);
    assert!(restored.composters_mut().harvest(pos));
    assert_eq!(restored.composter_signal(pos), 0);
    assert!(!restored.composters_mut().harvest(pos));
}
