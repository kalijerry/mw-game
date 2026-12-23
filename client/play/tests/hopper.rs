//! 每一种漏斗都接受信号控制。漏斗产线的玩法测试在 `client/glue/tests/hosted/hoppers.rs`。

#[test]
fn every_hopper_block_listens_to_signals() {
    for name in mw_mod_containers::hopper::HOPPER_BLOCKS {
        assert!(mw_circuit::RECEIVERS.contains(&name), "{name}");
    }
}
