//! #937 已接单的工场在区块移出、存读档之后，不等地形流入就照常生产，不丢不重。
//! 直接驱动单机与服务端共用的工厂线，台架见 `grid_saved`。
#![cfg(feature = "factory")]

mod grid_saved;
use grid_saved::{crusher_at, state, temp, Site, Snapshot};
use mw_save::{ChunkStore, DirStore, StateStore};
use mw_world::{BlockAccess, BlockRegistry, Registry, AIR};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    Stay,
    Away,
    RestartAway,
}

fn restart(site: &mut Site, now: u64, saved: &Snapshot) {
    let dir = temp(&format!("cold-{now}"));
    site.save(&dir);
    site.save(&dir);
    site.load(&dir);
    assert_eq!(&site.snapshot(now), saved, "同刻重复存读");
    std::fs::remove_dir_all(dir).unwrap();
}

fn run(route: Route) -> [Snapshot; 3] {
    let mut site = Site::open();
    // 125 毫秒一步，和帧时长无关。
    site.run(2_000, 16);
    let first = site.snapshot(2_000);
    if route != Route::Stay {
        site.evict();
        assert_eq!(site.snapshot(2_000), first);
    }
    if route == Route::RestartAway {
        restart(&mut site, 2_000, &first);
    }

    // 第一批交付、第二批过半后，在没有加载过工场地形的会话里再次保存。
    site.run(4_000, 32);
    let second = site.snapshot(6_000);
    if route == Route::RestartAway {
        restart(&mut site, 6_000, &second);
    }
    site.run(10_000, 80);
    let finished = site.snapshot(16_000);
    if route != Route::Stay {
        site.restore();
        let crusher = site.reg.lookup("base:crusher");
        assert_eq!(site.world.block(crusher_at()), crusher);
        assert_eq!(site.snapshot(16_000), finished, "返回时重复生产");
    }
    [first, second, finished]
}

#[test]
fn remote_restart_preserves_order_progress_before_terrain_arrives() {
    let reference = run(Route::Stay);
    // 每批 2 矿制 3 粉，持续 4 秒，每毫秒耗能 20。分别核对库存、在制和交付。
    for (i, state) in reference.iter().enumerate() {
        let m = &state.crusher;
        let (started, delivered, energy) = [(1, 0, 40_000), (2, 3, 120_000), (3, 9, 240_000)][i];
        assert_eq!(m.next_seq, started);
        assert_eq!(m.energy_used, energy);
        assert_eq!(
            m.input.iter().map(|s| s.count).sum::<u32>(),
            6 - 2 * started as u32
        );
        assert_eq!(m.output.iter().map(|s| s.count).sum::<u32>(), delivered);
        let reserved = m.output.iter().map(|s| s.reserved).sum::<u32>();
        if i < 2 {
            assert_eq!(m.order.as_ref().unwrap().remaining, 3 - started);
            assert_eq!(m.batches.len(), 1);
            assert_eq!(m.batches[0].progress_ms, 2_000);
            assert_eq!(reserved, 3);
        } else {
            assert!(m.batches.is_empty());
            assert_eq!(reserved, 0);
        }
    }
    assert_eq!(run(Route::Away), reference);
    assert_eq!(run(Route::RestartAway), reference);
}

#[test]
fn old_and_stale_indexes_fall_back_without_synthesizing_removed_devices() {
    use mw_save::paged::{read_paged, write_paged};
    let path = temp("index");
    let mut site = Site::open();
    site.run(2_000, 16);
    site.save(&path);
    site.run(2_000, 16);
    let original = site.snapshot(4_000);
    site.save(&path);
    // 设备没增没减，再存一次只重写记着时刻的目录。
    let sites = mw_save::inspect::inspect(&path).unwrap().parts["factory_sites"];
    assert!(sites.files > 1);
    assert_eq!(sites.written_files, 1);

    let reg = Registry::new();
    let mut store = DirStore::open(&path, &reg).unwrap();
    let bytes = store.read_state("factory_sites").unwrap().unwrap();
    let saved = read_paged(&mut store, "factory_sites", &bytes).unwrap();
    // 根里是版本 1 字节和时刻 8 字节。
    let mut root = saved.root.clone();
    assert_eq!(root.len(), 9);
    store.remove_state("factory_sites").unwrap();
    store.flush().unwrap();
    drop(store);
    site.load(&path);
    assert!(!site.state.industry.is_machine(crusher_at()));
    site.restore();
    assert_eq!(site.snapshot(4_000), original);

    // 用给定的根和最初那份位置重写索引，返回目录字节。
    let write = |root: &[u8]| {
        let mut store = DirStore::open(&path, &reg).unwrap();
        let revs: Vec<_> = saved.pages.iter().map(|p| (p.0, p.1)).collect();
        let mut page = |key| saved.pages.iter().find(|p| p.0 == key).unwrap().2.clone();
        let written = write_paged(
            &mut store,
            "factory_sites",
            root,
            &revs,
            &mut Default::default(),
            &mut page,
        );
        store.flush().unwrap();
        written.unwrap().directory
    };
    root[1..9].copy_from_slice(&3_999u64.to_le_bytes());
    write(&root);
    site.load(&path);
    assert!(!site.state.industry.is_machine(crusher_at()));
    site.restore();
    assert_eq!(site.snapshot(4_000), original);

    // 工场索引来自上一回有效保存。即使时钟相同，清单中的真实方块仍应优先。
    site.world.set_block(crusher_at(), AIR);
    site.feed();
    site.save(&path);
    root[1..9].copy_from_slice(&4_000u64.to_le_bytes());
    write(&root);
    site.load(&path);
    assert!(!site.state.industry.is_machine(crusher_at()));
    site.restore();
    assert_eq!(site.world.block(crusher_at()), Some(AIR));
    assert!(!site.state.industry.is_machine(crusher_at()));

    root[0] += 1;
    let bytes = write(&root);
    let mut store = DirStore::open(&path, &site.reg).unwrap();
    assert!(state(&site.reg, Some(&mut store)).is_err());
    drop(store);
    assert_eq!(
        DirStore::open_readonly(&path, &reg)
            .unwrap()
            .read_state_checked("factory_sites")
            .unwrap(),
        Some(bytes)
    );
    std::fs::remove_dir_all(path).unwrap();
}
