//! #937 跨三个区块布线，区块全部移出后与原地生产对比，再放回并读档。
#![cfg(feature = "factory")]

mod grid_bare;
use grid_bare::Site;
use mw_machine::MachineState;

fn run(leave: bool, n: u64, threads: usize) -> MachineState {
    let pool = mw_runtime::SimPool::new(threads).unwrap();
    let mut site = Site::open();
    // 装好三批原料，先在原地接单。纯卸载不能让正在加工的批次断电。
    if leave {
        site.evict();
    }
    site.run(14_000, n, Some(&pool));
    let actual = site.crusher();
    assert_eq!(site.now_ms(), 14_000);
    if leave {
        site.restore();
        assert_eq!(actual, site.crusher());
    }
    let dir = std::env::temp_dir().join(format!(
        "mw-grid-residency-{}-{leave}-{n}-{threads}",
        std::process::id()
    ));
    site.reopen(&dir);
    assert_eq!(site.now_ms(), 14_000);
    assert_eq!(actual, site.crusher());
    actual
}

#[test]
fn power_and_work_survive_eviction_return_and_save() {
    let reference = run(false, 112, 1);
    // 每批 2 矿产 3 粉，4 秒 × 20 单位/秒。三批共用 12 秒，末尾 2 秒空闲。
    assert_eq!(reference.next_seq, 3);
    assert_eq!(reference.output.iter().map(|s| s.count).sum::<u32>(), 9);
    assert_eq!(reference.energy_used, 240_000);
    assert_eq!(run(true, 1, 2), reference);
    assert_eq!(run(true, 112, 4), reference);
}
