//! 从 `vault_tower` 拆出：`a_missing_stabilizer_stops_the_tower_and_keeps_the_stock`、`removing_a_layer_below_the_stock_parks_the_tower_with_the_drain_hint`、`breaking_the_core_keeps_the_stock_until_it_is_rebuilt` 等。

use super::*;

#[test]
fn a_missing_stabilizer_stops_the_tower_and_keeps_the_stock() {
    both(|s| {
        s.build(1);
        s.run(1000, 100_000);
        s.world.set_block(at(STABILIZERS[0]), AIR);
        s.flush();
        assert_eq!(s.state.vault_towers.count(), 0);
        let r = s.reading();
        let c = at(STABILIZERS[0]);
        assert_eq!(
            r.status,
            TowerStatus::MissingStabilizers(vec![[c.x, c.y, c.z]])
        );
        assert_eq!(r.stored, 100_000);
        // 停止期间不再充电。
        s.run(1000, 50_000);
        assert_eq!(s.reading().stored, 100_000);
        s.put(STABILIZERS[0], "vault_stabilizer");
        s.flush();
        assert_eq!(s.reading().status, TowerStatus::Active);
        assert_eq!(s.reading().stored, 100_000);
        s.run(1000, 50_000);
        assert_eq!(s.reading().stored, 150_000);
    });
}

#[test]
fn removing_a_layer_below_the_stock_parks_the_tower_with_the_drain_hint() {
    both(|s| {
        s.build(3);
        s.set_stored(5_000_000_000);
        s.world.set_block(at([0, 3, 0]), AIR);
        s.flush();
        let r = s.reading();
        assert_eq!(
            (r.layers, r.capacity, r.stored),
            (2, 4_000_000_000, 5_000_000_000)
        );
        assert_eq!(r.status, TowerStatus::Overfull(1_000_000_000));
        assert_eq!(s.state.vault_towers.count(), 0);
        s.layer(3);
        s.flush();
        let r = s.reading();
        assert_eq!((r.layers, r.stored), (3, 5_000_000_000));
        assert_eq!(r.status, TowerStatus::Active);
    });
}

#[test]
fn breaking_the_core_keeps_the_stock_until_it_is_rebuilt() {
    both(|s| {
        s.build(2);
        s.run(1000, 100_000);
        s.world.set_block(CORE, AIR);
        s.flush();
        assert_eq!(s.state.vault_towers.count(), 0);
        assert!(s
            .state
            .vault_towers
            .reading(&s.state.industry.shop.factory, CORE)
            .is_none());
        s.put([0, 0, 0], "vault_core");
        s.flush();
        assert_eq!(s.reading().stored, 100_000);
    });
}

#[test]
fn the_tower_stock_survives_a_save_and_load() {
    let dir = std::env::temp_dir().join(format!("mw-vault-tower-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Site::open(None, false);
    s.build(2);
    s.run(1000, 100_000);
    let mut store = DirStore::create(&dir, &s.reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(s.state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let mut r = Site::open(Some(&mut store), false);
    r.world = s.world;
    r.now = s.now;
    r.state.align(s.now, &mut store).unwrap();
    let f = &mut r.state.industry.shop.factory;
    f.set_site_terminals_for("test", &[(at(SOURCE), source_spec())]);
    r.feed(&[WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))]);
    let rd = r.reading();
    assert_eq!(
        (rd.layers, rd.capacity, rd.stored),
        (2, 4_000_000_000, 100_000)
    );
    r.power(1000);
    r.run(1000, 50_000);
    assert_eq!(r.reading().stored, 150_000);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_blueprint_is_offered_only_when_the_registry_has_the_blocks() {
    let reg = Registry::new();
    assert!(VaultSite::blueprint(&reg).is_none());
}
