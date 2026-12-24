//! 从 `storage_array` 拆出：`a_chunk_leaving_beside_an_unrelated_edit_keeps_the_whole_charge`、`every_port_joins_the_grid_and_shares_one_stock`、`ports_on_separate_cables_stay_separate_and_share_the_charge` 等。

use super::*;

/// 一节单元所在的区块流出，同一批里旁边又放了不相干的方块：阵列按原样留在电网里，
/// 不能照剩下的一节容量截断。
#[test]
fn a_chunk_leaving_beside_an_unrelated_edit_keeps_the_whole_charge() {
    let mut s = Site::open(None);
    s.build("array_cell_t3", "structure_shell_t3");
    s.fill(3_500_000_000);
    let chunk = s.world.remove_chunk(EAST).unwrap();
    s.world.set_block(
        BlockPos::new(8, 1, 14),
        s.reg.lookup("base:structure_shell_t3").unwrap(),
    );
    s.flush_single_player();
    assert_eq!(s.store(), Some((4_000_000_000, 2, 3_500_000_000)));
    s.world.insert_chunk(EAST, chunk);
    s.flush_single_player();
    assert_eq!(s.store().map(|v| v.2), Some(3_500_000_000));
}

/// 第二个能量口同样入网并共用存量：容量和自放电不随口数变。换上更大的口后由它记存量，
/// 拆掉后交还原来的口，存量不丢。
#[test]
fn every_port_joins_the_grid_and_shares_one_stock() {
    let mut s = Site::open(None);
    s.build("array_cell_t3", "structure_shell_t3");
    s.fill(900_000_000);
    let ports = |s: &Site| {
        let f = &s.state.industry.shop.factory;
        let g = f.plant.grid();
        [[0, 0, 1], [1, 0, 1]].map(|d| {
            let i = f.power.site_store(at(d))?;
            let port = g.spec().stores[i];
            Some((port.shared.is_some(), port.capacity, port.leak, g.stored(i)))
        })
    };
    let primary = Some((false, 4_000_000_000, 2, 900_000_000));
    let extra = Some((true, 4_000_000_000, 0, 900_000_000));
    assert_eq!(ports(&s), [primary, None]);
    s.put([1, 0, 1], "energy_port_t3_w1");
    s.flush();
    assert_eq!(ports(&s), [primary, extra]);
    s.put([1, 0, 1], "energy_port_t5_w1");
    s.flush();
    assert_eq!(ports(&s), [extra, primary]);
    s.put([1, 0, 1], "structure_shell_t3");
    s.flush();
    assert_eq!(ports(&s), [primary, None]);
}

/// 两个能量口各走各的电缆：一侧发电网充入的存量记在两口共用的槽里，另一侧读得到，
/// 两个口不在同一个电网段。放电见 `mw-power` 的 `shared_store` 测试。
/// 手算：免费电源 100 单位/秒，自放电 2，1 秒净增 98,000 毫单位。
#[test]
fn ports_on_separate_cables_stay_separate_and_share_the_charge() {
    let mut s = Site::open(None);
    s.build("array_cell_t3", "structure_shell_t3");
    s.put([2, 0, 1], "energy_port_t3_w1");
    s.put([0, 0, 2], "cable_t3");
    s.put([2, 0, 2], "cable_t3");
    let source = SiteSpec {
        tier: 3,
        width: 1,
        priority: 0,
        kind: SiteKind::Source {
            kind: SourceKind::Free,
            max_output: 100,
        },
    };
    let f = &mut s.state.industry.shop.factory;
    f.set_site_terminals_for("test", &[(at([0, 0, 3]), source)]);
    s.flush();
    let f = &mut s.state.industry.shop.factory;
    let i = f.power.site_source(at([0, 0, 3])).unwrap();
    f.plant.grid_mut().set_free_output(i, 100);
    s.state.advance(1000).unwrap();
    let f = &s.state.industry.shop.factory;
    let g = f.plant.grid();
    let [a, b] = [[0, 0, 1], [2, 0, 1]].map(|d| f.power.site_store(at(d)).unwrap());
    let segment = |i: usize| g.topology().segment_of[g.spec().stores[i].port.node];
    assert_ne!(segment(a), segment(b));
    assert_eq!((g.stored(a), g.stored(b)), (98_000, 98_000));
}

/// 充电来源默认只收免费能量；改成全部来源后存量不变，读档后设置还在。
#[test]
fn the_charge_source_is_a_setting_that_keeps_the_stock_and_is_saved() {
    let mode = |s: &Site| {
        let f = &s.state.industry.shop.factory;
        let i = f.power.site_store(at([0, 0, 1])).unwrap();
        f.plant.grid().spec().stores[i].charge
    };
    let mut s = Site::open(None);
    s.build("array_cell_t3", "structure_shell_t3");
    s.fill(5_000_000);
    assert_eq!(mode(&s), ChargeMode::FreeOnly);
    let f = &mut s.state.industry.shop.factory;
    assert!(s.state.storage.set_charge_from_any(f, O, true));
    assert_eq!(mode(&s), ChargeMode::Any);
    assert_eq!(s.store().map(|v| v.2), Some(5_000_000));
    let saved = s.state.storage.save(&s.state.industry.shop.factory);
    let mut r = Site::open(None);
    r.state.storage.load(&saved).unwrap();
    r.build("array_cell_t3", "structure_shell_t3");
    assert_eq!(mode(&r), ChargeMode::Any);
    assert_eq!(r.store().map(|v| v.2), Some(5_000_000));
}
